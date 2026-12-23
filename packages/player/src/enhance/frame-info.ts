import type { Size } from "@maggi-stream/core";

export interface FrameInfo {
  /** Pixel grid as stored in the file, which matters for the 8x8 blocks. */
  pixels: Size;
  hdr: boolean;
}

/** Inspects the current frame. Returns `null` while none is available. */
export function readFrameInfo(video: HTMLVideoElement): FrameInfo | null {
  if (video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA || video.videoWidth === 0) return null;
  const shown = { width: video.videoWidth, height: video.videoHeight };
  let frame: VideoFrame;
  try {
    frame = new VideoFrame(video);
  } catch {
    return { pixels: shown, hdr: false };
  }
  const transfer: string | null = frame.colorSpace.transfer;
  const visible = frame.visibleRect;
  frame.close();
  const rotated = visible !== null && visible.width > visible.height !== shown.width > shown.height;
  return {
    pixels: visible && !rotated ? { width: visible.width, height: visible.height } : shown,
    hdr: transfer === "pq" || transfer === "hlg",
  };
}
