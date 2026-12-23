import { describe, expect, it } from "vitest";
import { letterbox, renderSize } from "./geometry.ts";

describe("letterbox", () => {
  it("adds bars above and below a wide picture", () => {
    expect(letterbox({ width: 1920, height: 1080 }, 2.4)).toEqual({ x: 0, y: 140, width: 1920, height: 800 });
  });

  it("adds bars beside a narrow picture", () => {
    expect(letterbox({ width: 1920, height: 1080 }, 4 / 3)).toEqual({ x: 240, y: 0, width: 1440, height: 1080 });
  });

  it("fills a surface of the same shape completely", () => {
    expect(letterbox({ width: 2560, height: 1440 }, 1280 / 720)).toEqual({ x: 0, y: 0, width: 2560, height: 1440 });
  });

  it("never becomes empty or leaves the surface", () => {
    expect(letterbox({ width: 3, height: 1 }, 100)).toEqual({ x: 0, y: 0, width: 3, height: 1 });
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
