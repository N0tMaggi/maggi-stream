import type { CaptionEvent, CaptionLanguage } from "./captions.ts";
import type { EnhanceSettings, EnhanceTarget } from "./enhance.ts";
import type { Size } from "./framing.ts";
import type { PlaybackSource } from "./media.ts";

/** Why a video cannot be played. The UI has a text for every code. */
export type PlaybackProblem =
  | "connection-lost" | "not-decodable" | "unsupported-file" | "unsupported-stream" | "invalid-stream" | "not-allowed"
  | "stream-gone" | "player-missing" | "player-stopped" | "not-loaded" | "unknown-format" | "nothing-to-play"
  | "no-audio-output" | "no-video-output" | "unknown";

/** Why the custom pipeline cannot run. The UI has a text for every code. */
export type PipelineProblem =
  | "needs-https" | "no-webgpu" | "no-video-textures" | "no-frame-callback" | "no-graphics-card" | "software-rendering"
  | "foreign-video" | "hdr-video" | "video-too-large" | "graphics-failed";

/** What comes in and what it is calculated to. */
export interface PictureSize {
  /** The film with square pixels. */
  source: Size;
  /** The part on screen. `null` when maggi-stream leaves the size to the browser or the output. */
  calculated: Size | null;
  /** Calculated pixels per film pixel. */
  scale: number;
}

export interface PlayerState {
  status: "idle" | "loading" | "playing" | "paused" | "buffering" | "ended" | "error";
  error: PlaybackProblem | null;
  positionSeconds: number;
  durationSeconds: number;
  bufferedSeconds: number;
  /** 0 to 1. */
  volume: number;
  muted: boolean;
  rate: number;
  /** `null` until the first frame is known. */
  picture: PictureSize | null;
}

export interface PlayerCapabilities {
  /** Which controls of `ENHANCE_CONTROLS` have an effect here. */
  target: EnhanceTarget;
  /** False when the custom pipeline cannot run (for example no WebGPU). */
  customPipeline: boolean;
  customPipelineReason: PipelineProblem | null;
  rtxSuperResolution: boolean;
  rtxHdr: boolean;
  /** Before/after split view. */
  compare: boolean;
}

/** What draws the picture at the moment. */
export type RendererInfo =
  | { kind: "browser"; problem: PipelineProblem | null }
  | {
    kind: "webgpu";
    upscaler: EnhanceSettings["upscaler"];
    /** Size the picture is calculated in. */
    size: { width: number; height: number } | null;
    /** Below 1 when the graphics card cannot keep up. */
    scale: number;
  }
  /** `decoder` is `null` when the processor decodes. */
  | { kind: "mpv"; output: string; decoder: string | null };

export interface PlayerStats {
  sourceWidth: number;
  sourceHeight: number;
  /** The visible part of the picture in device pixels. */
  outputWidth: number;
  outputHeight: number;
  droppedFrames: number;
  totalFrames: number;
  /** GPU or CPU time per frame of the custom pipeline, if it runs. */
  frameTimeMs: number | null;
  /** Audio/video offset in milliseconds, if known. */
  avSyncMs: number | null;
  renderer: RendererInfo;
}

export interface SubtitleStyle {
  /** 1 is the usual size. */
  scale: number;
  /** Height in CSS pixels that the controls cover at the bottom. */
  coveredPixels: number;
}

/** What the media controls of the system show. */
export interface NowPlaying {
  title: string;
  /** The series of an episode, otherwise empty. */
  subtitle: string;
  /** Whether there is something to go on to. */
  next: boolean;
}

export type MediaKey = "play" | "pause" | "next" | "previous";

/**
 * One video surface. The web implementation wraps a `<video>` element, the
 * desktop implementation drives mpv. Neither knows about React.
 */
/** What somebody has done in the window of `setPopOut`. */
export type PopOutEvent =
  | { type: "togglePlay" | "toggleMute" | "next" | "return" | "close" }
  | { type: "skip" | "seek"; seconds: number }
  | { type: "louder"; change: number };

export interface PlayerBackend {
  readonly kind: "web" | "desktop";
  capabilities(): Promise<PlayerCapabilities>;
  /** Attaches the surface so that it fills `host`. */
  mount(host: HTMLElement): Promise<void>;
  /** Replaces the current source and starts playing at `source.startSeconds`. */
  load(source: PlaybackSource): Promise<void>;
  play(): Promise<void>;
  pause(): Promise<void>;
  seek(seconds: number): Promise<void>;
  setVolume(volume: number): void;
  setMuted(muted: boolean): void;
  setRate(rate: number): void;
  /** Applies live, without interrupting playback. */
  setEnhance(settings: EnhanceSettings): void;
  /** Split position from 0 to 1 with the original on the left, `null` for off. */
  setCompare(split: number | null): void;
  /** Only where subtitles are drawn outside of the page, out of reach of its CSS. */
  setSubtitleStyle?(style: SubtitleStyle): void;
  /**
   * Shows subtitles made from the sound of the film, `null` for none. Also applies to
   * everything loaded later. Only where `Platform.captions` offers it.
   */
  setCaptions?(language: CaptionLanguage | null, onEvent: (event: CaptionEvent) => void): void;
  /** Media keys and the media controls of the system. Only where the browser does not offer them. */
  setMedia?(playing: NowPlaying, onKey: (key: MediaKey) => void): void;
  /**
   * Moves the film into a small window of its own, or back. That window only reports what
   * is done in it. Only where the app can open one.
   */
  setPopOut?: ((open: boolean, onEvent: (event: PopOutEvent) => void) => void) | undefined;
  getState(): PlayerState;
  subscribe(listener: (state: PlayerState) => void): () => void;
  stats(): Promise<PlayerStats>;
  destroy(): Promise<void>;
}
