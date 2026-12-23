import type { PipelineProblem } from "@maggi-stream/core";

export type GpuSupport = { supported: true; adapter: GPUAdapter } | { supported: false; reason: PipelineProblem };

/** Checks whether this browser can run the custom pipeline. */
export async function probeGpu(): Promise<GpuSupport> {
  const unsupported = (reason: PipelineProblem): GpuSupport => ({ supported: false, reason });
  if (!window.isSecureContext) return unsupported("needs-https");
  // The DOM types claim that these always exist.
  const gpu = navigator.gpu as GPU | undefined;
  if (!gpu) return unsupported("no-webgpu");
  if (!("importExternalTexture" in GPUDevice.prototype)) {
    return unsupported("no-video-textures");
  }
  if (!("requestVideoFrameCallback" in HTMLVideoElement.prototype)) {
    return unsupported("no-frame-callback");
  }
  const adapter = await gpu.requestAdapter().catch(() => null);
  if (!adapter) return unsupported("no-graphics-card");
  if (adapter.info.isFallbackAdapter) return unsupported("software-rendering");
  return { supported: true, adapter };
}

export function requestDevice(adapter: GPUAdapter): Promise<GPUDevice> {
  return adapter.requestDevice({
    requiredFeatures: adapter.features.has("timestamp-query") ? ["timestamp-query"] : [],
    requiredLimits: { maxTextureDimension2D: adapter.limits.maxTextureDimension2D },
  });
}
