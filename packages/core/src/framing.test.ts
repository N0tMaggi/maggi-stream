import { describe, expect, it } from "vitest";
import { DEFAULT_ENHANCE, type FrameSettings } from "./enhance.ts";
import { framePicture, resolutionName, targetScale } from "./framing.ts";

const HD = { width: 1920, height: 1080 };
const PHONE = { width: 1080, height: 2400 };
const frame = (surface: typeof HD, aspect: number, change: Partial<FrameSettings> = {}) =>
  framePicture(surface, aspect, { ...DEFAULT_ENHANCE, ...change });

describe("fit", () => {
  it.each([
    ["bars above and below a wide picture", HD, 2.4, { x: 0, y: 140, width: 1920, height: 800 }],
    ["bars beside a narrow picture", HD, 4 / 3, { x: 240, y: 0, width: 1440, height: 1080 }],
    ["a portrait picture", HD, 9 / 16, { x: 656, y: 0, width: 608, height: 1080 }],
    ["a portrait surface", PHONE, 16 / 9, { x: 0, y: 896, width: 1080, height: 608 }],
    ["the same shape", { width: 2560, height: 1440 }, 1280 / 720, { x: 0, y: 0, width: 2560, height: 1440 }],
    ["an extreme shape", { width: 3, height: 1 }, 100, { x: 0, y: 0, width: 3, height: 1 }],
  ])("shows everything: %s", (_name, surface, aspect, expected) => {
    expect(frame(surface, aspect)).toEqual({ picture: expected, visible: expected });
  });
});

describe("fill", () => {
  it.each([
    ["wide", HD, 2.4, { x: -336, y: 0, width: 2592, height: 1080 }],
    ["4:3", HD, 4 / 3, { x: 0, y: -180, width: 1920, height: 1440 }],
    ["portrait", HD, 0.5, { x: 0, y: -1380, width: 1920, height: 3840 }],
    ["wide on a portrait surface", PHONE, 2.4, { x: -2340, y: 0, width: 5760, height: 2400 }],
  ])("cuts off the edges: %s", (_name, surface, aspect, picture) => {
    expect(frame(surface, aspect, { fit: "fill" })).toEqual({ picture, visible: { x: 0, y: 0, ...surface } });
  });

  it("leaves no gap on any surface size", () => {
    for (let width = 300; width < 340; width++) {
      for (const aspect of [4 / 3, 1.7778, 2.39, 0.5625]) {
        const surface = { width, height: 201 };
        expect(frame(surface, aspect, { fit: "fill" }).visible).toEqual({ x: 0, y: 0, ...surface });
      }
    }
  });
});

it("stretches any shape over the whole surface", () => {
  const expected = { x: 0, y: 0, ...HD };
  expect(frame(HD, 4 / 3, { fit: "stretch" })).toEqual({ picture: expected, visible: expected });
  expect(frame(HD, 4 / 3, { fit: "stretch", aspect: "2.39:1" }).picture).toEqual(expected);
});

describe("aspect", () => {
  it("replaces the shape stored in the file", () => {
    expect(frame(HD, 16 / 9, { aspect: "4:3" }).picture).toEqual({ x: 240, y: 0, width: 1440, height: 1080 });
    expect(frame(HD, 4 / 3, { aspect: "2.39:1" }).picture).toEqual({ x: 0, y: 138, width: 1920, height: 803 });
  });

  it("works together with fill", () => {
    expect(frame(HD, 16 / 9, { aspect: "4:3", fit: "fill" }).picture).toEqual({ x: 0, y: -180, width: 1920, height: 1440 });
  });
});

describe("zoom", () => {
  it("grows over the bars around the centre", () => {
    expect(frame(HD, 4 / 3, { zoom: 1.2 })).toEqual({
      picture: { x: 96, y: -108, width: 1728, height: 1296 },
      visible: { x: 96, y: 0, width: 1728, height: 1080 },
    });
  });

  it("removes the bars of a wide film inside a 16:9 file on a wide surface", () => {
    const wide = { width: 2390, height: 1000 };
    const { picture, visible } = frame(wide, 16 / 9, { zoom: 1.35 });
    expect(visible).toEqual({ x: 0, y: 0, ...wide });
    expect((picture.width * 9) / 16).toBeCloseTo(picture.height, -1);
  });

  it("applies to stretched pictures as well", () => {
    expect(frame(HD, 1, { fit: "stretch", zoom: 1.5 }).picture).toEqual({ x: -480, y: -270, width: 2880, height: 1620 });
  });
});

it("fits the visible part into the target", () => {
  expect(targetScale({ width: 2560, height: 1440 }, "auto")).toBe(1);
  expect(targetScale({ width: 2560, height: 1440 }, "4k")).toBe(1.5);
  expect(targetScale({ width: 1920, height: 1440 }, "1080p")).toBe(0.75);
  expect(targetScale({ width: 2560, height: 1071 }, "1080p")).toBe(0.75);
});

it.each([
  [1920, 1080, "1080p"], [1920, 800, "1080p"], [1440, 1080, "1080p"], [1916, 1072, "1080p"],
  [1280, 534, "720p"], [1024, 576, "576p"], [853, 480, "480p"], [2560, 1440, "1440p"],
  [3840, 1607, "4K"], [4096, 1716, "4K"], [3840, 2160, "4K"], [7680, 4320, "8K"], [1725, 970, "970p"],
])("calls %i x %i %s", (width, height, name) => {
  expect(resolutionName({ width, height })).toBe(name);
});
