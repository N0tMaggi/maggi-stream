import type {
  EnhanceSettings, PictureSize, PlaybackProblem, PlaybackSource, PlayerBackend, PlayerCapabilities, PlayerState, PlayerStats,
} from "@maggi-stream/core";
import { Enhancer } from "./enhance/enhancer.ts";
import type { AttachContext } from "./playback/attachment.ts";
import { attachFile } from "./playback/file-source.ts";
import { attachHls } from "./playback/hls-source.ts";
import { IDLE, nextFacts, statusOf, type PlaybackEvent } from "./playback/status.ts";
import { SubtitleOverlay } from "./playback/subtitles.ts";
import { Surface } from "./surface.ts";

export interface WebPlayerOptions {
  /** `capabilities()` would now answer differently, for example for an HDR source. */
  onCapabilitiesChange?: () => void;
}

interface Session {
  source: PlaybackSource;
  abort: AbortController;
  /** Start or recovery position until the first frame is there. */
  resumeAt: number;
}

const clamp = (value: number, min: number, max: number): number => Math.min(max, Math.max(min, value));

const isDomError = (error: unknown, name: string): boolean => error instanceof DOMException && error.name === name;

const samePicture = (a: PictureSize | null, b: PictureSize | null): boolean => JSON.stringify(a) === JSON.stringify(b);

const sameState = (a: PlayerState, b: PlayerState): boolean =>
  (Object.keys(a) as (keyof PlayerState)[]).every((key) => key === "picture" || a[key] === b[key])
  && samePicture(a.picture, b.picture);

export class WebPlayer implements PlayerBackend {
  readonly kind = "web";
  readonly #surface: Surface;
  readonly #enhancer: Enhancer;
  readonly #subtitles: SubtitleOverlay;
  readonly #listeners = new Set<(state: PlayerState) => void>();
  readonly #lifetime = new AbortController();
  #session: Session | null = null;
  #facts = IDLE;
  #rate = 1;
  #state: PlayerState;

  constructor({ onCapabilitiesChange }: WebPlayerOptions = {}) {
    this.#surface = new Surface(() => this.#enhancer.update());
    this.#enhancer = new Enhancer(this.#surface, () => onCapabilitiesChange?.(), () => this.#publish());
    this.#subtitles = new SubtitleOverlay(this.#video, this.#surface.subtitles);
    this.#state = this.#snapshot();
    const { signal } = this.#lifetime;
    this.#video.addEventListener("volumechange", () => this.#publish(), { signal });
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "visible") this.#enhancer.update();
    }, { signal });
  }

  get #video(): HTMLVideoElement {
    return this.#surface.video;
  }

  async capabilities(): Promise<PlayerCapabilities> {
    const reason = await this.#enhancer.availability();
    return {
      target: "webgpu",
      customPipeline: reason === null,
      customPipelineReason: reason,
      rtxSuperResolution: false,
      rtxHdr: false,
      compare: reason === null,
    };
  }

  async mount(host: HTMLElement): Promise<void> {
    this.#surface.mount(host);
  }

  /** Never rejects: playback problems are reported through the state. */
  async load(source: PlaybackSource): Promise<void> {
    this.#lifetime.signal.throwIfAborted();
    this.#detach();
    const session: Session = { source, abort: new AbortController(), resumeAt: Math.max(0, source.startSeconds) };
    this.#session = session;
    this.#dispatch({ type: "load" });
    this.#observe(session);
    if (source.subtitleUrl !== null) this.#loadSubtitles(source.subtitleUrl, session);

    const context: AttachContext = {
      video: this.#video,
      source,
      signal: session.abort.signal,
      resumeAt: () => session.resumeAt,
      onReattached: () => {
        this.#video.playbackRate = this.#rate;
        if (!this.#facts.paused) void this.#startPlayback(session);
      },
      onFatal: (problem) => this.#fail(session, problem),
    };
    try {
      if (source.protocol === "hls") await attachHls(context);
      else attachFile(context);
    } catch {
      this.#fail(session, "player-missing");
    }
    if (this.#session !== session || this.#facts.error !== null) return;
    this.#video.playbackRate = this.#rate;
    // The viewer may have paused while the source was being attached.
    if (!this.#facts.paused) await this.#startPlayback(session);
  }

  async play(): Promise<void> {
    if (!this.#session || this.#facts.error !== null) return;
    this.#dispatch({ type: "play" });
    await this.#startPlayback(this.#session);
  }

  async pause(): Promise<void> {
    this.#video.pause();
    this.#dispatch({ type: "pause" });
  }

  async seek(seconds: number): Promise<void> {
    const session = this.#session;
    if (!session || this.#facts.error !== null || !Number.isFinite(seconds)) return;
    const duration = this.#state.durationSeconds;
    const target = clamp(seconds, 0, duration > 0 ? duration : Infinity);
    session.resumeAt = target;
    if (this.#video.readyState >= HTMLMediaElement.HAVE_METADATA) this.#video.currentTime = target;
    this.#publish();
  }

  setVolume(volume: number): void {
    if (Number.isFinite(volume)) this.#video.volume = clamp(volume, 0, 1);
  }

  setMuted(muted: boolean): void {
    this.#video.muted = muted;
  }

  setRate(rate: number): void {
    if (!Number.isFinite(rate)) return;
    this.#rate = clamp(rate, 0.25, 4);
    this.#video.playbackRate = this.#rate;
    this.#publish();
  }

  setEnhance(settings: EnhanceSettings): void {
    this.#surface.setFrame(settings);
    this.#enhancer.setSettings(settings);
  }

  setCompare(split: number | null): void {
    this.#enhancer.setSplit(split);
  }

  /** The same object until something changes, so it can serve as a store snapshot. */
  getState(): PlayerState {
    return this.#state;
  }

  subscribe(listener: (state: PlayerState) => void): () => void {
    this.#listeners.add(listener);
    return () => { this.#listeners.delete(listener); };
  }

  async stats(): Promise<PlayerStats> {
    const { videoWidth, videoHeight } = this.#video;
    const { droppedVideoFrames, totalVideoFrames } = this.#video.getVideoPlaybackQuality();
    const { renderer, frameTimeMs, avSyncMs, skippedFrames } = this.#enhancer.stats();
    const output = this.#surface.framing().visible;
    return {
      sourceWidth: videoWidth,
      sourceHeight: videoHeight,
      outputWidth: output.width,
      outputHeight: output.height,
      droppedFrames: droppedVideoFrames + skippedFrames,
      totalFrames: totalVideoFrames,
      frameTimeMs,
      avSyncMs,
      renderer,
    };
  }

  async destroy(): Promise<void> {
    if (this.#lifetime.signal.aborted) return;
    this.#lifetime.abort();
    this.#listeners.clear();
    this.#detach();
    this.#enhancer.destroy();
    this.#surface.destroy();
  }

  /** Ends the current source so that none of its events can arrive any more. */
  #detach(): void {
    this.#session?.abort.abort();
    this.#session = null;
    this.#subtitles.clear();
    this.#enhancer.resetSource();
    this.#video.pause();
    // Loading an empty element drops its queued events and frees the decoder.
    this.#video.removeAttribute("src");
    this.#video.load();
    this.#dispatch({ type: "unload" });
  }

  #observe(session: Session): void {
    const video = this.#video;
    const on = (names: readonly (keyof HTMLVideoElementEventMap)[], handler: () => void): void => {
      for (const name of names) video.addEventListener(name, handler, { signal: session.abort.signal });
    };
    on(["loadedmetadata"], () => {
      if (Math.abs(video.currentTime - session.resumeAt) > 0.5) video.currentTime = session.resumeAt;
      this.#publish();
    });
    // Every handler checks the element itself, in case a browser delivers a late event of the old source.
    const has = (readyState: number): boolean => video.readyState >= readyState;
    on(["loadeddata"], () => {
      if (!has(HTMLMediaElement.HAVE_CURRENT_DATA)) return;
      this.#dispatch({ type: "ready" });
      this.#enhancer.update();
    });
    on(["playing", "canplay", "canplaythrough", "seeked"], () => {
      if (has(HTMLMediaElement.HAVE_FUTURE_DATA)) this.#dispatch({ type: "flow" });
    });
    on(["seeked"], () => this.#enhancer.update());
    on(["play"], () => { if (!video.paused) this.#dispatch({ type: "play" }); });
    const syncPause = (): void => {
      if (this.#facts.ready && video.paused && !video.ended) this.#dispatch({ type: "pause" });
    };
    on(["pause"], syncPause);
    on(["waiting"], () => this.#dispatch({ type: "stall" }));
    on(["seeking"], () => {
      this.#dispatch({ type: "seek" });
      syncPause(); // Seeking back from the end leaves the video paused without an event.
    });
    on(["ended"], () => { if (video.ended) this.#dispatch({ type: "end" }); });
    on(["resize"], () => this.#enhancer.update());
    on(["timeupdate"], () => {
      // After a failure the element may be empty and must not reset the position.
      if (this.#facts.ready && has(HTMLMediaElement.HAVE_METADATA)) session.resumeAt = video.currentTime;
      this.#publish();
    });
    on(["progress", "durationchange", "ratechange"], () => this.#publish());
  }

  #loadSubtitles(url: string, session: Session): void {
    this.#subtitles.load(url, session.abort.signal).catch((error: unknown) => {
      if (!session.abort.signal.aborted) console.warn("Subtitles could not be loaded.", error);
    });
  }

  async #startPlayback(session: Session): Promise<void> {
    try {
      await this.#video.play();
    } catch (error) {
      if (this.#session !== session) return;
      // The browser wants a click first. Other failures arrive as an error event.
      if (isDomError(error, "NotAllowedError")) this.#dispatch({ type: "pause" });
    }
  }

  #fail(session: Session, problem: PlaybackProblem): void {
    if (this.#session !== session) return;
    session.abort.abort();
    this.#video.pause();
    this.#dispatch({ type: "fail", problem });
  }

  #dispatch(event: PlaybackEvent): void {
    this.#facts = nextFacts(this.#facts, event);
    this.#publish();
  }

  #publish(): void {
    const next = this.#snapshot();
    if (sameState(this.#state, next)) return;
    this.#state = next;
    for (const listener of [...this.#listeners]) listener(next);
  }

  #snapshot(): PlayerState {
    const video = this.#video;
    const session = this.#session;
    const hasFrame = this.#facts.ready && this.#facts.error === null && video.readyState > 0;
    const position = hasFrame ? video.currentTime : session?.resumeAt ?? 0;
    const known = Number.isFinite(video.duration) && video.duration > 0 ? video.duration : null;
    return {
      status: statusOf(this.#facts),
      error: this.#facts.error,
      positionSeconds: position,
      durationSeconds: session ? known ?? session.source.durationSeconds ?? 0 : 0,
      bufferedSeconds: session ? bufferedUntil(video.buffered, position) : 0,
      volume: video.volume,
      muted: video.muted,
      rate: this.#rate,
      picture: hasFrame ? this.#picture() : null,
    };
  }

  #picture(): PictureSize | null {
    const { videoWidth: width, videoHeight: height } = this.#video;
    if (width === 0 || height === 0) return null;
    const calculated = this.#enhancer.calculatedSize();
    return { source: { width, height }, calculated: calculated?.size ?? null, scale: calculated?.scale ?? 1 };
  }
}

/** End of the buffered range that contains the position. */
function bufferedUntil(ranges: TimeRanges, position: number): number {
  for (let index = 0; index < ranges.length; index++) {
    if (ranges.start(index) <= position + 0.1 && ranges.end(index) >= position) return ranges.end(index);
  }
  return position;
}
