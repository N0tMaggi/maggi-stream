export interface Size {
  width: number;
  height: number;
}

export interface Rect extends Size {
  x: number;
  y: number;
}

/** Everything a render plan needs to know about sizes, in device pixels. */
export interface Layout {
  canvas: Size;
  /** Where the picture sits inside the canvas. */
  display: Rect;
  /** Pixel grid of the decoded frame. */
  source: Size;
  /** Resolution the detail passes run at. */
  render: Size;
}

export interface RenderLimits {
  maxDimension: number;
  maxPixels: number;
}

/** Centres a picture of the given aspect ratio inside `outer` without cropping. */
export function letterbox(outer: Size, aspect: number): Rect {
  const width = Math.max(1, Math.min(outer.width, Math.round(outer.height * aspect)));
  const height = Math.max(1, Math.min(outer.height, Math.round(outer.width / aspect)));
  return {
    x: Math.floor((outer.width - width) / 2),
    y: Math.floor((outer.height - height) / 2),
    width,
    height,
  };
}

/** Scales the display size and keeps the result inside the device limits. */
export function renderSize(display: Size, scale: number, limits: RenderLimits): Size {
  const allowed = Math.min(
    scale,
    limits.maxDimension / display.width,
    limits.maxDimension / display.height,
    Math.sqrt(limits.maxPixels / (display.width * display.height)),
  );
  return {
    width: Math.max(1, Math.floor(display.width * allowed)),
    height: Math.max(1, Math.floor(display.height * allowed)),
  };
}

export const sameSize = (a: Size, b: Size): boolean => a.width === b.width && a.height === b.height;
