import { DEFAULT_ENHANCE, framePicture, type FrameSettings, type Size } from "@maggi-stream/core";
import { describe, expect, it } from "vitest";
import { layoutFor, renderSize, type Layout } from "./geometry.ts";

const LIMITS = { maxDimension: 16384, maxPixels: 1e9 };

function layout(canvas: Size, frame: Size, change: Partial<FrameSettings> = {}, aspect = frame.width / frame.height): Layout {
  return layoutFor(canvas, frame, framePicture(canvas, aspect, { ...DEFAULT_ENHANCE, ...change }), 1, LIMITS);
}

describe("layoutFor", () => {
  const QHD = { width: 2560, height: 1440 };
  const OLD = { width: 960, height: 720 };
  const WIDE = { width: 1280, height: 536 };

  it("processes the whole frame while nothing is cut off", () => {
    for (const change of [{}, { fit: "stretch" }, { aspect: "16:9" }] as const) {
      const { source, image, display } = layout(QHD, OLD, change);
      expect(source).toEqual({ x: 0, y: 0, ...OLD });
      expect(image).toEqual(display);
    }
  });

  it("skips the rows that Fill cuts off a narrow film", () => {
    const { source, image, display, render } = layout(QHD, OLD, { fit: "fill" });
    // 540 of 720 rows are visible, the rest is margin.
    expect(source).toEqual({ x: 0, y: 72, width: 960, height: 576 });
    expect(image).toEqual({ x: 0, y: -48, width: 2560, height: 1536 });
    expect(display).toEqual({ x: 0, y: 0, ...QHD });
    expect(render).toEqual({ width: 2560, height: 1536 });
  });

  it("skips the columns that Fill cuts off a wide film", () => {
    const { source } = layout(QHD, WIDE, { fit: "fill" });
    expect(source).toMatchObject({ y: 0, height: 536 });
    expect(source.width).toBeLessThan(1010);
  });

  it("uses the stored pixels of a frame whose pixels are not square", () => {
    const { source, image } = layout(QHD, { width: 720, height: 576 }, {}, 16 / 9);
    expect(source).toEqual({ x: 0, y: 0, width: 720, height: 576 });
    expect(image).toEqual({ x: 0, y: 0, ...QHD });
  });

  it("covers the screen, starts at compression blocks and stays in place at every zoom", () => {
    for (const frame of [OLD, WIDE, { width: 533, height: 947 }]) {
      for (const canvas of [QHD, { width: 811, height: 1377 }]) {
        for (let zoom = 1; zoom <= 2; zoom += 0.07) {
          const { picture } = framePicture(canvas, frame.width / frame.height, { fit: "fill", aspect: "file", zoom });
          const { source, image } = layout(canvas, frame, { fit: "fill", zoom });
          expect([source.x % 8, source.y % 8]).toEqual([0, 0]);
          expect(image.x).toBeLessThanOrEqual(0);
          expect(image.y).toBeLessThanOrEqual(0);
          expect(image.x + image.width).toBeGreaterThanOrEqual(canvas.width);
          expect(image.y + image.height).toBeGreaterThanOrEqual(canvas.height);
          // The driver engine shows the same frame pixel at most half a screen pixel away.
          const place = picture.x + (source.x * picture.width) / frame.width;
          expect(Math.abs(place - image.x)).toBeLessThanOrEqual(0.5);
        }
      }
    }
  });
});

describe("renderSize", () => {
  const display = { width: 2560, height: 1440 };

  it("scales within the limits", () => {
    expect(renderSize(display, 1.5, { maxDimension: 8192, maxPixels: 1e9 })).toEqual({ width: 3840, height: 2160 });
  });

  it("respects the largest texture and keeps the shape", () => {
    expect(renderSize(display, 2, { maxDimension: 3840, maxPixels: 1e9 })).toEqual({ width: 3840, height: 2160 });
  });

  it("respects the pixel budget", () => {
    const { width, height } = renderSize(display, 2, { maxDimension: 8192, maxPixels: 6_000_000 });
    expect(width * height).toBeLessThanOrEqual(6_000_000);
    expect(width / height).toBeCloseTo(16 / 9, 2);
  });
});
