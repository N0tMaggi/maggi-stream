import {
  DEFAULT_ENHANCE, targetScale, type CaptionEvent, type CaptionLanguage, type EnhanceSettings, type MediaKey, type NowPlaying, type PictureSize, type PlaybackSource, type PlayerBackend, type PlayerCapabilities,
  type PlayerState, type PopOutEvent, type SubtitleStyle,
} from "@maggi-stream/core";

const WIDTH = 1280;
const HEIGHT = 720;
const TICK_SECONDS = 0.25;

export const WEB_CAPABILITIES: PlayerCapabilities = {
  target: "webgpu",
  customPipeline: true,
  customPipelineReason: null,
  rtxSuperResolution: false,
  rtxHdr: false,
  compare: true,
};

/** Plays a drawn test picture. Lets the UI and its tests run without media. */
export class FakePlayer implements PlayerBackend {
  readonly kind = "web";
  readonly loaded: PlaybackSource[] = [];
  enhance: EnhanceSettings = { ...DEFAULT_ENHANCE };
  compare: number | null = null;
  subtitleStyle: SubtitleStyle | null = null;
  captions: CaptionLanguage | null = null;
  onCaptions: (event: CaptionEvent) => void = () => undefined;
  media: NowPlaying | null = null;
  onKey: (key: MediaKey) => void = () => undefined;
  poppedOut = false;
  onPopOut: (event: PopOutEvent) => void = () => undefined;
  /** Number of following `load` calls that end in an error. */
  failures = 0;
  destroyed = false;
  onLoad: (source: PlaybackSource) => void = () => undefined;
  onDestroy: () => void = () => undefined;

  private readonly canvas = document.createElement("canvas");
  private readonly listeners = new Set<(state: PlayerState) => void>();
  private readonly info: PlayerCapabilities;
  private timer: ReturnType<typeof setInterval> | undefined;
  private state: PlayerState = {
    status: "idle", error: null, positionSeconds: 0, durationSeconds: 0, bufferedSeconds: 0, volume: 1, muted: false, rate: 1,
    picture: null,
  };

  constructor(info: PlayerCapabilities = WEB_CAPABILITIES) {
    this.info = info;
  }

  capabilities = async () => this.info;

  async mount(host: HTMLElement) {
    this.canvas.width = WIDTH;
    this.canvas.height = HEIGHT;
    this.canvas.className = "size-full object-contain";
    host.append(this.canvas);
    this.timer = setInterval(() => this.tick(), TICK_SECONDS * 1000);
  }

  async load(source: PlaybackSource) {
    this.loaded.push(source);
    if (this.failures > 0) {
      this.failures -= 1;
      this.set({ status: "error", error: "not-decodable" });
      return;
    }
    this.set({
      status: "playing", error: null, positionSeconds: source.startSeconds,
      durationSeconds: source.durationSeconds ?? 0, bufferedSeconds: source.startSeconds + 90,
      picture: this.picture(),
    });
    this.onLoad(source);
  }

  play = async () => this.set({ status: "playing" });
  pause = async () => this.set({ status: "paused" });
  seek = async (seconds: number) => this.set({ positionSeconds: seconds, bufferedSeconds: seconds + 90 });
  setVolume = (volume: number) => this.set({ volume });
  setMuted = (muted: boolean) => this.set({ muted });
  setRate = (rate: number) => this.set({ rate });
  setEnhance = (settings: EnhanceSettings) => {
    this.enhance = settings;
    this.set(this.state.picture ? { picture: this.picture() } : {});
  };
  setCompare = (split: number | null) => {
    this.compare = split;
    this.draw();
  };
  setSubtitleStyle = (style: SubtitleStyle) => {
    this.subtitleStyle = style;
  };
  setCaptions = (language: CaptionLanguage | null, onEvent: (event: CaptionEvent) => void) => {
    this.captions = language;
    this.onCaptions = onEvent;
    if (language) onEvent("working");
  };
  setMedia = (playing: NowPlaying, onKey: (key: MediaKey) => void) => {
    this.media = playing;
    this.onKey = onKey;
  };
  setPopOut = (open: boolean, onEvent: (event: PopOutEvent) => void) => {
    this.poppedOut = open;
    this.onPopOut = onEvent;
  };
  getState = () => this.state;
  subscribe = (listener: (state: PlayerState) => void) => {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  };
  stats = async () => ({
    sourceWidth: WIDTH, sourceHeight: HEIGHT, outputWidth: 2560, outputHeight: 1440, droppedFrames: 2,
    totalFrames: Math.round(this.state.positionSeconds * 24),
    frameTimeMs: this.enhance.engine === "custom" ? 4.2 : null, avSyncMs: 3, renderer: { kind: "browser" as const, problem: null },
  });
  destroy = async () => {
    clearInterval(this.timer);
    this.canvas.remove();
    this.listeners.clear();
    this.destroyed = true;
    this.onDestroy();
  };

  /** A 720p film on a 1440p screen. */
  private picture(): PictureSize {
    const { engine, targetResolution } = this.enhance;
    const source = { width: WIDTH, height: HEIGHT };
    if (engine === "native") return { source, calculated: null, scale: 1 };
    const scale = 2 * targetScale({ width: 2 * WIDTH, height: 2 * HEIGHT }, targetResolution);
    return { source, calculated: { width: WIDTH * scale, height: HEIGHT * scale }, scale };
  }

  private set(change: Partial<PlayerState>) {
    this.state = { ...this.state, ...change };
    this.draw();
    this.listeners.forEach((listener) => listener(this.state));
  }

  private tick() {
    const { status, positionSeconds, durationSeconds, rate } = this.state;
    if (status !== "playing") return;
    const next = positionSeconds + TICK_SECONDS * rate;
    this.set(
      next >= durationSeconds
        ? { positionSeconds: durationSeconds, status: "ended" }
        : { positionSeconds: next, bufferedSeconds: Math.min(durationSeconds, next + 90) },
    );
  }

  private draw() {
    const context = this.canvas.getContext("2d");
    if (!context) return;
    this.paint(context, "none");
    if (this.enhance.engine === "native") return;
    const { brightness, contrast, saturation, sharpen } = this.enhance;
    context.save();
    context.beginPath();
    context.rect((this.compare ?? 0) * WIDTH, 0, WIDTH, HEIGHT);
    context.clip();
    this.paint(
      context,
      `brightness(${100 + brightness}%) contrast(${100 + contrast + sharpen / 4}%) saturate(${100 + saturation + sharpen / 2}%)`,
    );
    context.restore();
  }

  private paint(context: CanvasRenderingContext2D, filter: string) {
    const sway = Math.sin(this.state.positionSeconds / 4) * 30;
    context.filter = filter;
    context.fillStyle = "#54657a";
    context.fillRect(0, 0, WIDTH, HEIGHT);
    context.fillStyle = "#d8c9a4";
    context.beginPath();
    context.arc(900 + sway, 210, 80, 0, Math.PI * 2);
    context.fill();
    context.fillStyle = "#3d4a3f";
    context.beginPath();
    context.moveTo(0, 470);
    context.lineTo(420 + sway, 300);
    context.lineTo(760, 480);
    context.lineTo(1050, 380);
    context.lineTo(WIDTH, 500);
    context.lineTo(WIDTH, HEIGHT);
    context.lineTo(0, HEIGHT);
    context.fill();
    context.fillStyle = "#22282a";
    context.fillRect(0, 590, WIDTH, 130);
    context.filter = "none";
  }
}
