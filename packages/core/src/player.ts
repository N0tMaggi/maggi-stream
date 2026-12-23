import type { EnhanceSettings, EnhanceTarget } from "./enhance.ts";
import type { PlaybackSource } from "./media.ts";

export interface PlayerState {
  status: "idle" | "loading" | "playing" | "paused" | "buffering" | "ended" | "error";
  error: string | null;
  positionSeconds: number;
  durationSeconds: number;
  bufferedSeconds: number;
  /** 0 to 1. */
  volume: number;
  muted: boolean;
  rate: number;
}

export interface PlayerCapabilities {
  /** Which controls of `ENHANCE_CONTROLS` have an effect here. */
  target: EnhanceTarget;
  /** False when the custom pipeline cannot run (for example no WebGPU). */
  customPipeline: boolean;
  customPipelineReason: string | null;
  rtxSuperResolution: boolean;
  rtxHdr: boolean;
  /** Before/after split view. */
  compare: boolean;
}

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
  renderer: string;
}

/**
 * One video surface. The web implementation wraps a `<video>` element, the
 * desktop implementation drives mpv. Neither knows about React.
 */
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
  getState(): PlayerState;
  subscribe(listener: (state: PlayerState) => void): () => void;
  stats(): Promise<PlayerStats>;
  destroy(): Promise<void>;
}
