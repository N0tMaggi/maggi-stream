import type { EnhanceSettings, FrameSettings } from "./enhance.ts";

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

const TARGET_SIZES: Readonly<Record<Exclude<EnhanceSettings["targetResolution"], "auto">, Size>> = {
  "1080p": { width: 1920, height: 1080 },
  "1440p": { width: 2560, height: 1440 },
  "4k": { width: 3840, height: 2160 },
};

/**
 * Factor from the size on screen to the target resolution. The visible part of
 * the picture is fitted into the target, so zooming in never costs more.
 */
export function targetScale(visible: Size, target: EnhanceSettings["targetResolution"]): number {
  if (target === "auto") return 1;
  const { width, height } = TARGET_SIZES[target];
  return Math.min(width / visible.width, height / visible.height);
}

/**
 * `1080p` or `4K`. A film counts by the 16:9 picture it fits into, so 1920 x 800
 * is 1080p too. Slightly cropped sizes get the usual name.
 */
export function resolutionName({ width, height }: Size): string {
  const lines = Math.max(height, (width * 9) / 16);
  // Cinema 4K is 4096 pixels wide.
  if (lines > 2130 && lines <= 2304) return "4K";
  const usual = [480, 576, 720, 1080, 1440, 4320].find((name) => Math.abs(lines - name) <= name * 0.01);
  if (usual === 4320) return "8K";
  return `${usual ?? Math.round(lines)}p`;
}
