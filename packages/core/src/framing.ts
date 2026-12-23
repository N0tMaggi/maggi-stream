import type { FrameSettings } from "./enhance.ts";

export interface Size {
  width: number;
  height: number;
}

export interface Rect extends Size {
  x: number;
  y: number;
}

export interface Framing {
  /** The whole picture. Reaches beyond the surface where it is cut off. */
  picture: Rect;
  /** The part of the picture that lies on the surface. */
  visible: Rect;
}

function ratioOf(aspect: FrameSettings["aspect"], fileAspect: number): number {
  if (aspect === "file") return fileAspect;
  const [width, height] = aspect.split(":").map(Number) as [number, number];
  return width / height;
}

/** Shape of the picture before zooming. The surface has whole pixels, so it never gets a gap from rounding. */
function fittedSize({ width, height }: Size, aspect: number, fit: FrameSettings["fit"]): Size {
  switch (fit) {
    case "fit":
      return { width: Math.min(width, height * aspect), height: Math.min(height, width / aspect) };
    case "fill":
      return { width: Math.max(width, height * aspect), height: Math.max(height, width / aspect) };
    case "stretch":
      return { width, height };
  }
}

function clip(start: number, length: number, limit: number): [start: number, length: number] {
  const from = Math.max(0, start);
  return [from, Math.min(limit, start + length) - from];
}

/**
 * Places a picture on a surface, centred and in whole device pixels. Everything
 * that draws or measures the picture uses this, so that all of it lines up.
 * `fileAspect` is the shape the picture should have according to its file.
 */
export function framePicture(surface: Size, fileAspect: number, { fit, aspect, zoom }: FrameSettings): Framing {
  const fitted = fittedSize(surface, ratioOf(aspect, fileAspect), fit);
  const width = Math.max(1, Math.round(fitted.width * zoom));
  const height = Math.max(1, Math.round(fitted.height * zoom));
  const picture = {
    x: Math.floor((surface.width - width) / 2), y: Math.floor((surface.height - height) / 2), width, height,
  };
  const [x, visibleWidth] = clip(picture.x, width, surface.width);
  const [y, visibleHeight] = clip(picture.y, height, surface.height);
  return { picture, visible: { x, y, width: visibleWidth, height: visibleHeight } };
}
