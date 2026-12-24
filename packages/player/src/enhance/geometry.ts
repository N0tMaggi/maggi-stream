import type { Framing, Rect, Size } from "@maggi-stream/core";

/** Everything a render plan needs to know about sizes, in device pixels unless noted. */
export interface Layout {
  canvas: Size;
  /** The part of the picture that is on screen. */
  display: Rect;
  /** Pixel grid of the decoded frame. */
  frame: Size;
  /** The part of the frame that is processed, in frame pixels. */
  source: Rect;
  /** Where that part lies on the canvas. Reaches slightly beyond it where the picture is cut off. */
  image: Rect;
  /** Resolution the detail passes run at. */
  render: Size;
}

export interface RenderLimits {
  maxDimension: number;
  maxPixels: number;
}

/** Compression works in blocks of this size, so a cropped frame has to start at one. */
const BLOCK = 8;
/** Frame pixels kept beyond the screen, so that filters do not see the cut. */
const MARGIN = 16;

interface Span {
  start: number;
  length: number;
}

/** One axis of the crop: the frame pixels needed for the visible span, and where they lie on the canvas. */
function cropSpan(frame: number, picture: Span, visible: Span): { source: Span; image: Span } {
  const scale = picture.length / frame;
  const outward = visible.start - picture.start;
  const from = Math.max(0, Math.floor((outward / scale - MARGIN) / BLOCK) * BLOCK);
  const to = Math.min(frame, Math.ceil(((outward + visible.length) / scale + MARGIN) / BLOCK) * BLOCK);
  const start = Math.round(from * scale);
  return {
    source: { start: from, length: to - from },
    image: { start: picture.start + start, length: Math.max(1, Math.round(to * scale) - start) },
  };
}

/** Plans the sizes so that hardly any work goes into parts of the picture that are cut off. */
export function layoutFor(
  canvas: Size, frame: Size, { picture, visible }: Framing, scale: number, limits: RenderLimits,
): Layout {
  const across = cropSpan(
    frame.width, { start: picture.x, length: picture.width }, { start: visible.x, length: visible.width });
  const down = cropSpan(
    frame.height, { start: picture.y, length: picture.height }, { start: visible.y, length: visible.height });
  const rect = (x: Span, y: Span): Rect => ({ x: x.start, y: y.start, width: x.length, height: y.length });
  const image = rect(across.image, down.image);
  return {
    canvas, display: visible, frame, source: rect(across.source, down.source), image,
    render: renderSize(image, scale, limits),
  };
}

/** Scales the image size and keeps the result inside the device limits. */
export function renderSize(image: Size, scale: number, limits: RenderLimits): Size {
  const allowed = Math.min(
    scale,
    limits.maxDimension / image.width,
    limits.maxDimension / image.height,
    Math.sqrt(limits.maxPixels / (image.width * image.height)),
  );
  return {
    width: Math.max(1, Math.floor(image.width * allowed)),
    height: Math.max(1, Math.floor(image.height * allowed)),
  };
}

/** What a layout makes of the visible part of the picture. `scale` is calculated pixels per frame pixel. */
export function calculatedSize({ display, source, image, render }: Layout): { size: Size; scale: number } {
  return {
    size: {
      width: Math.round((display.width * render.width) / image.width),
      height: Math.round((display.height * render.height) / image.height),
    },
    scale: Math.min(render.width / source.width, render.height / source.height),
  };
}

export const sameSize = (a: Size, b: Size): boolean => a.width === b.width && a.height === b.height;

export const sizeOf = ({ width, height }: Size): Size => ({ width, height });
