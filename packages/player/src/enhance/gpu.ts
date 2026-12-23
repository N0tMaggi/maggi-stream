export type GpuSupport = { supported: true; adapter: GPUAdapter } | { supported: false; reason: string };

/** Checks whether this browser can run the custom pipeline. */
export async function probeGpu(): Promise<GpuSupport> {
  const unsupported = (reason: string): GpuSupport => ({ supported: false, reason });
  if (!window.isSecureContext) return unsupported("WebGPU needs HTTPS.");
  // The DOM types claim that these always exist.
  const gpu = navigator.gpu as GPU | undefined;
  if (!gpu) return unsupported("This browser has no WebGPU.");
  if (!("importExternalTexture" in GPUDevice.prototype)) {
    return unsupported("This browser cannot use video in WebGPU.");
  }
  if (!("requestVideoFrameCallback" in HTMLVideoElement.prototype)) {
    return unsupported("This browser does not report video frames.");
  }
  const adapter = await gpu.requestAdapter().catch(() => null);
  if (!adapter) return unsupported("No usable graphics card was found.");
  if (adapter.info.isFallbackAdapter) return unsupported("Hardware acceleration is switched off.");
  return { supported: true, adapter };
}

export function requestDevice(adapter: GPUAdapter): Promise<GPUDevice> {
  return adapter.requestDevice({
    requiredFeatures: adapter.features.has("timestamp-query") ? ["timestamp-query"] : [],
    requiredLimits: { maxTextureDimension2D: adapter.limits.maxTextureDimension2D },
  });
}
