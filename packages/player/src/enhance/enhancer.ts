import {
  DEFAULT_ENHANCE, targetScale, type EnhanceSettings, type PipelineProblem, type RendererInfo, type Size,
} from "@maggi-stream/core";
import { RetryBudget } from "../retry-budget.ts";
import type { Surface } from "../surface.ts";
import { readFrameInfo, type FrameInfo } from "./frame-info.ts";
import { calculatedSize, layoutFor, type Layout, type RenderLimits } from "./geometry.ts";
import { Governor } from "./governor.ts";
import { probeGpu, requestDevice, type GpuSupport } from "./gpu.ts";
import { Renderer } from "./renderer.ts";

/** 5K. Only a screen beyond that would show more. */
const MAX_RENDER_PIXELS = 5120 * 2880;
const MAX_FRAMES_IN_FLIGHT = 3;
const DEVICE_RECOVERIES = 2;
const RECOVERY_WINDOW_MS = 60_000;
/** A single failed frame is harmless, a series of them is not. */
const TOLERATED_ERRORS = 5;
const ERROR_WINDOW_MS = 10_000;
const TIME_SMOOTHING = 0.1;
const DEFAULT_FRAME_MS = 1000 / 24;

interface Gpu {
  device: GPUDevice;
  renderer: Renderer;
  limits: RenderLimits;
}

export interface EnhancerStats {
  renderer: RendererInfo;
  frameTimeMs: number | null;
  avSyncMs: number | null;
  skippedFrames: number;
}

/**
 * Decides whether the plain video or the canvas is on screen and feeds video
 * frames to the renderer. Any failure ends in the plain video with a reason.
 */
export class Enhancer {
  readonly #surface: Surface;
  readonly #onAvailabilityChange: () => void;
  readonly #onSizeChange: () => void;
  readonly #governor = new Governor();
  readonly #recoveries = new RetryBudget(DEVICE_RECOVERIES, RECOVERY_WINDOW_MS);
  readonly #errors = new RetryBudget(TOLERATED_ERRORS, ERROR_WINDOW_MS);
  #support: Promise<GpuSupport> | null = null;
  #settings: EnhanceSettings = { ...DEFAULT_ENHANCE };
  #split: number | null = null;
  #gpu: Gpu | null = null;
  #starting = false;
  #active = false;
  #destroyed = false;
  /** Holds for this player, for example a missing GPU. */
  #unavailable: PipelineProblem | null = null;
  /** Holds until the next source, for example HDR. */
  #sourceProblem: PipelineProblem | null = null;
  #frameInfo: FrameInfo | null = null;
  #frameInfoFor = "";
  #videoCallback: number | null = null;
  #redraw: number | null = null;
  #frameIndex = 0;
  #inFlight = 0;
  readonly #submitTimes: number[] = [];
  #skipped = 0;
  #lastMediaTime: number | null = null;
  #lastPresented = 0;
  #frameMs = DEFAULT_FRAME_MS;
  #frameTimeMs: number | null = null;
  #avSyncMs: number | null = null;

  constructor(surface: Surface, onAvailabilityChange: () => void, onSizeChange: () => void) {
    this.#surface = surface;
    this.#onAvailabilityChange = onAvailabilityChange;
    this.#onSizeChange = onSizeChange;
  }

  /** Why the custom pipeline cannot run right now, `null` when it can. */
  async availability(): Promise<PipelineProblem | null> {
    const support = await this.#probe();
    return support.supported ? this.#unavailable ?? this.#sourceProblem : support.reason;
  }

  setSettings(settings: EnhanceSettings): void {
    const { upscaler, targetResolution, engine } = this.#settings;
    if (settings.upscaler !== upscaler || settings.targetResolution !== targetResolution
      || settings.engine !== engine) {
      this.#governor.reset();
    }
    this.#settings = { ...settings };
    this.update();
  }

  setSplit(split: number | null): void {
    this.#split = split === null ? null : Math.min(1, Math.max(0, split));
    this.#requestRedraw();
  }

  /** Call when the source is replaced. */
  resetSource(): void {
    this.#stop();
    this.#frameInfo = null;
    this.#frameInfoFor = "";
    this.#governor.reset();
    this.#skipped = 0;
    this.#frameMs = DEFAULT_FRAME_MS;
    if (this.#sourceProblem !== null) {
      this.#sourceProblem = null;
      this.#onAvailabilityChange();
    }
  }

  /** Call whenever settings, frame, size or visibility changed. */
  update(): void {
    if (this.#destroyed) return;
    const blocked = this.#settings.engine === "native"
      || this.#unavailable !== null || this.#sourceProblem !== null;
    if (blocked) {
      this.#stop();
    } else if (this.#gpu) {
      this.#listen();
      this.#requestRedraw();
    } else {
      void this.#start();
    }
  }

  /** Size of the visible part of the picture as it is calculated, `null` while the plain video is on screen. */
  calculatedSize(): { size: Size; scale: number } | null {
    const layout = this.#active ? this.#gpu?.renderer.layout : null;
    return layout ? calculatedSize(layout) : null;
  }

  stats(): EnhancerStats {
    if (!this.#active) {
      const problem = this.#settings.engine === "custom" ? this.#unavailable ?? this.#sourceProblem : null;
      return {
        renderer: { kind: "browser", problem },
        frameTimeMs: null, avSyncMs: null, skippedFrames: 0,
      };
    }
    return {
      renderer: {
        kind: "webgpu",
        upscaler: this.#settings.upscaler,
        size: this.#gpu?.renderer.layout?.render ?? null,
        scale: this.#governor.scale,
      },
      frameTimeMs: this.#frameTimeMs,
      avSyncMs: this.#avSyncMs,
      skippedFrames: this.#skipped,
    };
  }

  destroy(): void {
    this.#destroyed = true;
    this.#stop();
    this.#dropGpu();
  }

  #probe(): Promise<GpuSupport> {
    this.#support ??= probeGpu();
    return this.#support;
  }

  async #start(): Promise<void> {
    if (this.#starting) return;
    this.#starting = true;
    try {
      const support = await this.#probe();
      if (this.#destroyed) return;
      if (!support.supported) {
        this.#fail(support.reason);
        return;
      }
      const device = await requestDevice(support.adapter);
      if (this.#destroyed) {
        device.destroy();
        return;
      }
      this.#useDevice(device);
    } catch (error) {
      this.#fail("graphics-failed", error);
    } finally {
      this.#starting = false;
    }
    this.update();
  }

  #useDevice(device: GPUDevice): void {
    const renderer = new Renderer(device, this.#surface.canvas, (ms) => this.#measured(ms));
    this.#gpu = {
      device, renderer,
      limits: { maxDimension: device.limits.maxTextureDimension2D, maxPixels: MAX_RENDER_PIXELS },
    };
    this.#inFlight = 0;
    this.#submitTimes.length = 0;
    device.addEventListener("uncapturederror", ({ error }) => {
      if (this.#gpu?.device !== device) return;
      const fatal = error instanceof GPUOutOfMemoryError || this.#errors.take() === null;
      if (fatal) this.#fail("graphics-failed", error.message);
    });
    void device.lost.then(({ message }) => {
      if (this.#gpu?.device === device) this.#recover(message);
    });
  }

  #recover(message: string): void {
    this.#stop();
    this.#gpu = null;
    // An adapter can only create one device, so the next start needs a new one.
    this.#support = null;
    if (this.#recoveries.take() === null) this.#fail("graphics-failed", message);
    else this.update();
  }

  /** `cause` only goes to the console, for bug reports. */
  #fail(reason: PipelineProblem, cause?: unknown): void {
    if (this.#unavailable !== null || this.#destroyed) return;
    if (cause !== undefined) console.warn("The picture enhancement has stopped.", cause);
    this.#unavailable = reason;
    this.#stop();
    this.#dropGpu();
    this.#onAvailabilityChange();
  }

  #blockSource(reason: PipelineProblem, cause?: unknown): void {
    if (cause !== undefined) console.warn("This video cannot be enhanced.", cause);
    this.#sourceProblem = reason;
    this.#stop();
    this.#onAvailabilityChange();
  }

  #dropGpu(): void {
    const gpu = this.#gpu;
    this.#gpu = null;
    gpu?.renderer.destroy();
    gpu?.device.destroy();
  }

  #stop(): void {
    const { video, canvas } = this.#surface;
    if (this.#videoCallback !== null) video.cancelVideoFrameCallback(this.#videoCallback);
    if (this.#redraw !== null) cancelAnimationFrame(this.#redraw);
    this.#videoCallback = null;
    this.#redraw = null;
    this.#lastMediaTime = null;
    this.#frameTimeMs = null;
    this.#avSyncMs = null;
    this.#gpu?.renderer.release();
    canvas.style.display = "none";
    if (!this.#active) return;
    this.#active = false;
    this.#onSizeChange();
  }

  #listen(): void {
    this.#videoCallback ??= this.#surface.video.requestVideoFrameCallback(this.#onVideoFrame);
  }

  readonly #onVideoFrame = (now: DOMHighResTimeStamp, metadata: VideoFrameCallbackMetadata): void => {
    this.#videoCallback = null;
    this.#trackTiming(metadata);
    this.#frameIndex = (this.#frameIndex + 1) % 0x100000;
    if (this.#inFlight >= MAX_FRAMES_IN_FLIGHT) {
      this.#skipped += 1;
      this.#judge(this.#frameMs * 2, now);
    } else {
      this.#draw();
    }
    // Drawing may have found a reason to stop.
    if (this.#gpu && this.#sourceProblem === null && this.#unavailable === null) this.#listen();
  };

  /** Draws the current frame again, for example after a change while paused. */
  #requestRedraw(): void {
    if (!this.#gpu || this.#settings.engine === "native") return;
    this.#redraw ??= requestAnimationFrame(() => {
      this.#redraw = null;
      this.#draw();
    });
  }

  #trackTiming({ mediaTime, presentedFrames }: VideoFrameCallbackMetadata): void {
    const { video } = this.#surface;
    if (this.#lastMediaTime !== null) {
      const frames = Math.max(1, presentedFrames - this.#lastPresented);
      const interval = ((mediaTime - this.#lastMediaTime) * 1000) / frames / (video.playbackRate || 1);
      if (interval > 4 && interval < 200) this.#frameMs += (interval - this.#frameMs) * TIME_SMOOTHING;
      const offset = (mediaTime - video.currentTime) * 1000;
      this.#avSyncMs = this.#avSyncMs === null
        ? offset : this.#avSyncMs + (offset - this.#avSyncMs) * TIME_SMOOTHING;
    }
    this.#lastMediaTime = mediaTime;
    this.#lastPresented = presentedFrames;
  }

  #draw(): void {
    const { video, canvas } = this.#surface;
    const gpu = this.#gpu;
    // Importing without a decoded frame, for example during a seek, is an error.
    if (video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA) return;
    const layout = gpu && this.#layout(gpu.limits);
    if (!gpu || !layout) return;
    let resized = false;
    try {
      const previous = gpu.renderer.layout;
      const compiling = gpu.renderer.prepare(this.#settings, layout);
      if (compiling) {
        compiling.then(
          () => this.#requestRedraw(),
          (error: unknown) => { if (this.#gpu === gpu) this.#fail("graphics-failed", error); },
        );
        if (!gpu.renderer.layout) return;
      }
      gpu.renderer.render(video, this.#settings, { frame: this.#frameIndex, split: this.#split });
      resized = gpu.renderer.layout !== previous;
    } catch (error) {
      const foreign = error instanceof DOMException && error.name === "SecurityError";
      if (foreign) this.#blockSource("foreign-video");
      // Right after a seek the browser may not have the frame on the GPU yet.
      else if (this.#errors.take() === null) this.#blockSource("graphics-failed", error);
      else this.#requestRedraw();
      return;
    }
    this.#trackSubmission(gpu);
    if (!this.#active) {
      this.#active = true;
      canvas.style.display = "block";
      resized = true;
    }
    if (resized) this.#onSizeChange();
  }

  #layout(limits: RenderLimits): Layout | null {
    const { video, size } = this.#surface;
    const key = `${video.videoWidth}x${video.videoHeight}`;
    if (this.#frameInfoFor !== key || !this.#frameInfo) {
      this.#frameInfo = readFrameInfo(video);
      this.#frameInfoFor = key;
    }
    const info = this.#frameInfo;
    if (!info || size.width === 0 || size.height === 0) return null;
    if (info.hdr) {
      this.#blockSource("hdr-video");
      return null;
    }
    if (Math.max(info.pixels.width, info.pixels.height) > limits.maxDimension) {
      this.#blockSource("video-too-large");
      return null;
    }
    const framing = this.#surface.framing();
    const scale = targetScale(framing.visible, this.#settings.targetResolution) * this.#governor.scale;
    return layoutFor(size, info.pixels, framing, scale, limits);
  }

  #trackSubmission(gpu: Gpu): void {
    this.#inFlight += 1;
    this.#submitTimes.push(performance.now());
    void gpu.device.queue.onSubmittedWorkDone().then(() => {
      if (this.#gpu !== gpu) return;
      this.#inFlight -= 1;
      const submitted = this.#submitTimes.shift();
      if (submitted !== undefined && !gpu.renderer.measuresGpuTime) {
        this.#measured(performance.now() - submitted);
      }
    });
  }

  #measured(milliseconds: number): void {
    if (!this.#active) return;
    this.#frameTimeMs = this.#frameTimeMs === null
      ? milliseconds : this.#frameTimeMs + (milliseconds - this.#frameTimeMs) * TIME_SMOOTHING;
    if (!this.#surface.video.paused) this.#judge(milliseconds, performance.now());
  }

  #judge(milliseconds: number, now: number): void {
    if (this.#governor.sample(milliseconds, this.#frameMs, now)) this.#requestRedraw();
  }
}
