import {
  DEFAULT_ENHANCE, type CaptionEvent, type CaptionLanguage, type EnhanceSettings, type MediaKey, type NowPlaying, type PlaybackProblem, type PlaybackSource, type PlayerBackend, type PlayerCapabilities,
  type PlayerState, type PlayerStats, type PopOutEvent, type RendererInfo, type SubtitleStyle,
} from "@maggi-stream/core";
import { Channel, invoke } from "@tauri-apps/api/core";
import { PlayerStartError, type PlayerStartProblem } from "../../web/src/platform/platform.ts";
import { toCaptionFilm } from "./captions.ts";
import { call } from "./ipc.ts";
import { LatestSender } from "./latest.ts";
import { toMpvSource } from "./source.ts";
import { isLinux } from "./system.ts";

/** Same as `PlayerState`, with the words of mpv for errors. */
type MpvState = Omit<PlayerState, "error"> & { error: string | null };

type PageEvent = { type: "state"; state: MpvState } | { type: "capabilities" } | { type: "key"; key: MediaKey } | { type: "popOut"; event: PopOutEvent } | { type: "closed" };

type Control =
  | { type: "play" } | { type: "pause" }
  | { type: "seek"; seconds: number }
  | { type: "volume"; volume: number }
  | { type: "muted"; muted: boolean }
  | { type: "rate"; rate: number }
  | { type: "subtitleStyle"; scale: number; raised: number };

/** Fixed texts of `mpv_error_string` for files that failed. */
const PROBLEMS: Readonly<Record<string, PlaybackProblem>> = {
  "loading failed": "not-loaded",
  "unrecognized file format": "unknown-format",
  "no audio or video data played": "nothing-to-play",
  "audio output initialization failed": "no-audio-output",
  "video output initialization failed": "no-video-output",
};

/** The codes in `src-tauri/src/error.rs`. */
const START_PROBLEMS: ReadonlySet<string> = new Set<PlayerStartProblem>(["mpv-missing", "mpv-too-old"]);

async function openPlayer(events: Channel<PageEvent>): Promise<number> {
  try {
    return await invoke<number>("player_open", { events });
  } catch (error) {
    const { code } = (typeof error === "object" && error !== null ? error : {}) as { code?: unknown };
    throw new PlayerStartError(START_PROBLEMS.has(String(code)) ? (code as PlayerStartProblem) : "unknown");
  }
}

/** `crates/mpv` names the output and the decoder, as in `mpv gpu-next, d3d11va`. */
function toRenderer(text: string): RendererInfo {
  const [output = "mpv", decoder = null] = text.split(", ");
  return { kind: "mpv", output, decoder: decoder === "software decoding" ? null : decoder };
}

export interface MpvPlayerOptions {
  onCapabilitiesChange?(): void;
}

const IDLE: PlayerState = {
  status: "idle", error: null, positionSeconds: 0, durationSeconds: 0, bufferedSeconds: 0, volume: 1, muted: false, rate: 1,
  picture: null,
};

/**
 * Drives mpv, whose picture sits behind the page. `mount` keeps the native
 * surface below `host`; everything above `host` has to be transparent.
 */
export class MpvPlayer implements PlayerBackend {
  readonly kind = "desktop";
  readonly #options: MpvPlayerOptions;
  readonly #listeners = new Set<(state: PlayerState) => void>();
  readonly #volume = new LatestSender<number>((volume) => this.#control({ type: "volume", volume }));
  readonly #position = new LatestSender<number>((seconds) => this.#control({ type: "seek", seconds }));
  readonly #enhance = new LatestSender<EnhanceSettings>((settings) => this.#call("player_enhance", { settings }));
  readonly #compare = new LatestSender<number | null>((split) => this.#call("player_compare", { split }));
  readonly #subtitles = new LatestSender<{ scale: number; raised: number }>((style) =>
    this.#control({ type: "subtitleStyle", ...style }));
  #id: number | null = null;
  #opening: Promise<void> | null = null;
  #destroyed = false;
  #host: HTMLElement | null = null;
  #resize: ResizeObserver | null = null;
  #state = IDLE;
  #settings: EnhanceSettings = DEFAULT_ENHANCE;
  #split: number | null = null;
  #subtitleStyle: SubtitleStyle = { scale: 1, coveredPixels: 0 };
  /** What mpv plays, `null` while that changes. */
  #loaded: PlaybackSource | null = null;
  #captions: { language: CaptionLanguage; onEvent(event: CaptionEvent): void } | null = null;
  /** For which player, film and language subtitles are being made. */
  #captionJob: string | null = null;
  #captionStep: Promise<void> = Promise.resolve();
  #media: { playing: NowPlaying; onKey(key: MediaKey): void } | null = null;

  #popOut = false;
  #onPopOut: (event: PopOutEvent) => void = () => undefined;

  /** The window managers of Linux do not let a window keep itself in front. */
  readonly setPopOut = isLinux() ? undefined : (open: boolean, onEvent: (event: PopOutEvent) => void): void => {
    this.#onPopOut = onEvent;
    if (open === this.#popOut) return;
    this.#popOut = open;
    this.#showPopOut();
  };

  constructor(options: MpvPlayerOptions = {}) {
    this.#options = options;
  }

  async capabilities(): Promise<PlayerCapabilities> {
    const rtx = await call<{ rtxSuperResolution: boolean; rtxHdr: boolean }>("player_capabilities");
    return { target: "mpv", customPipeline: true, customPipelineReason: null, compare: true, ...rtx };
  }

  async mount(host: HTMLElement): Promise<void> {
    this.#host = host;
    await this.#open();
    this.#resize = new ResizeObserver(() => {
      this.#place();
      this.#placeSubtitles();
    });
    this.#resize.observe(host);
  }

  async load(source: PlaybackSource): Promise<void> {
    // mpv may have crashed on the previous file.
    await this.#open();
    this.#update({
      status: "loading", error: null, positionSeconds: source.startSeconds, durationSeconds: source.durationSeconds ?? 0,
    });
    this.#loaded = null;
    // The subtitles of the previous film must not get into this one.
    await this.#updateCaptions(source, false);
    await this.#call("player_load", { source: toMpvSource(source) });
    this.#loaded = source;
    void this.#updateCaptions(source, true);
  }

  play(): Promise<void> {
    return this.#control({ type: "play" });
  }

  pause(): Promise<void> {
    return this.#control({ type: "pause" });
  }

  async seek(seconds: number): Promise<void> {
    this.#position.push(seconds);
  }

  setVolume(volume: number): void {
    this.#update({ volume });
    this.#volume.push(volume);
  }

  setMuted(muted: boolean): void {
    this.#update({ muted });
    void this.#control({ type: "muted", muted }).catch(() => undefined);
  }

  setRate(rate: number): void {
    this.#update({ rate });
    void this.#control({ type: "rate", rate }).catch(() => undefined);
  }

  setEnhance(settings: EnhanceSettings): void {
    this.#settings = settings;
    this.#enhance.push(settings);
  }

  setCompare(split: number | null): void {
    this.#split = split;
    this.#compare.push(split);
  }

  setSubtitleStyle(style: SubtitleStyle): void {
    this.#subtitleStyle = style;
    this.#placeSubtitles();
  }

  setCaptions(language: CaptionLanguage | null, onEvent: (event: CaptionEvent) => void): void {
    this.#captions = language && { language, onEvent };
    if (this.#loaded || !language) void this.#updateCaptions(this.#loaded, true);
  }

  setMedia(playing: NowPlaying, onKey: (key: MediaKey) => void): void {
    this.#media = { playing, onKey };
    this.#showMedia();
  }

  getState(): PlayerState {
    return this.#state;
  }

  subscribe(listener: (state: PlayerState) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  async stats(): Promise<PlayerStats> {
    const stats = await this.#call<Omit<PlayerStats, "renderer"> & { renderer: string }>("player_stats");
    return { ...stats, renderer: toRenderer(stats.renderer) };
  }

  async destroy(): Promise<void> {
    this.#destroyed = true;
    this.#listeners.clear();
    this.#resize?.disconnect();
    // Otherwise a player that is still starting would stay behind.
    await this.#opening?.catch(() => undefined);
    await this.#close();
  }

  #open(): Promise<void> {
    if (this.#id !== null) return Promise.resolve();
    this.#opening ??= this.#start().finally(() => {
      this.#opening = null;
    });
    return this.#opening;
  }

  async #start(): Promise<void> {
    const events = new Channel<PageEvent>();
    const id = await openPlayer(events);
    this.#id = id;
    if (this.#destroyed) return this.#close();
    events.onmessage = (event) => this.#onEvent(id, event);
    this.#place();
    this.#enhance.push(this.#settings);
    this.#compare.push(this.#split);
    this.#placeSubtitles();
    this.#volume.push(this.#state.volume);
    this.#showMedia();
    if (this.#popOut) this.#showPopOut();
    await this.#control({ type: "muted", muted: this.#state.muted });
  }

  async #close(): Promise<void> {
    if (this.#id === null) return;
    const id = this.#id;
    this.#id = null;
    await call("player_close", { id });
  }

  #onEvent(id: number, event: PageEvent): void {
    if (id !== this.#id) return;
    switch (event.type) {
      case "state":
        this.#update({
          ...event.state, error: event.state.error === null ? null : (PROBLEMS[event.state.error] ?? "unknown"),
        });
        break;
      case "capabilities":
        this.#options.onCapabilitiesChange?.();
        break;
      case "key":
        this.#media?.onKey(event.key);
        break;
      case "popOut":
        this.#onPopOut(event.event);
        break;
      case "closed":
        void this.#close().catch(() => undefined);
        this.#update({ status: "error", error: "player-stopped" });
        break;
    }
  }

  /** Tells Rust how far `host` is from the edges of the page. */
  #place(): void {
    if (!this.#host || this.#id === null) return;
    const { left, top, right, bottom } = this.#host.getBoundingClientRect();
    // Hidden while the film has its own window. mpv must not have to draw into nothing.
    if (right <= left || bottom <= top) return;
    const insets = { left, top, right: innerWidth - right, bottom: innerHeight - bottom, pageWidth: innerWidth };
    void this.#call("player_place", { insets }).catch(() => undefined);
  }

  /** One step after the other. Goes on with what is running if it fits `source`. */
  #updateCaptions(source: PlaybackSource | null, start: boolean): Promise<void> {
    this.#captionStep = this.#captionStep.then(async () => {
      const film = this.#captions && source && toCaptionFilm(source, this.#captions.language);
      const job = film && JSON.stringify([this.#id, film]);
      if (job === this.#captionJob) return;
      const events = new Channel<CaptionEvent>();
      if (this.#captionJob !== null) {
        this.#captionJob = null;
        await this.#call("player_captions", { film: null, events }).catch(() => undefined);
      }
      if (!start || !film || this.#id === null) return;
      this.#captionJob = job;
      events.onmessage = (event) => {
        if (job === this.#captionJob) this.#captions?.onEvent(event);
      };
      await this.#call("player_captions", { film, events }).catch(() => {
        this.#captionJob = null;
        this.#captions?.onEvent("failed");
      });
    });
    return this.#captionStep;
  }

  #showPopOut(): void {
    void this.#call("player_pop_out", { open: this.#popOut }).catch(() => undefined);
  }

  #showMedia(): void {
    if (this.#media) void this.#call("player_media", { ...this.#media.playing }).catch(() => undefined);
  }

  #placeSubtitles(): void {
    const { scale, coveredPixels } = this.#subtitleStyle;
    const height = this.#host?.clientHeight;
    if (height) this.#subtitles.push({ scale, raised: coveredPixels / height });
    else if (coveredPixels === 0) this.#subtitles.push({ scale, raised: 0 });
  }

  #update(change: Partial<PlayerState>): void {
    if (this.#destroyed) return;
    this.#state = { ...this.#state, ...change };
    this.#listeners.forEach((listener) => listener(this.#state));
  }

  #control(control: Control): Promise<void> {
    return this.#call("player_control", { control });
  }

  async #call<T = void>(command: string, args: Record<string, unknown> = {}): Promise<T> {
    // Without a running mpv there is nothing to change. `#start` sends the current values.
    if (this.#id === null) return undefined as T;
    return call<T>(command, { id: this.#id, ...args });
  }
}
