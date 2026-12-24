import { expect, it } from "vitest";
import { BUILT_IN_PRESETS, DEFAULT_ENHANCE, ENHANCE_CONTROLS, isFrameKey, sanitizeEnhance } from "./enhance.ts";

it("treats exactly the settings of the picture format as framing", () => {
  for (const { key, group } of ENHANCE_CONTROLS) expect(isFrameKey(key)).toBe(group === "frame");
  for (const { settings } of BUILT_IN_PRESETS) expect(Object.keys(settings).some(isFrameKey)).toBe(false);
});

it("converts the render scale of older versions", () => {
  const target = (input: unknown) => sanitizeEnhance(input).targetResolution;
  expect([0.5, 0.75, 1, 1.25, 1.5, 2].map((renderScale) => target({ renderScale })))
    .toEqual(["1080p", "1080p", "auto", "auto", "4k", "4k"]);
  expect(target({ renderScale: 2, targetResolution: "1440p" })).toBe("1440p");
  expect(target({ renderScale: "2", targetResolution: "8k" })).toBe("auto");
});

it("accepts only known framings", () => {
  expect(sanitizeEnhance({ fit: "fill", aspect: "2.39:1", zoom: 9 })).toMatchObject({ fit: "fill", aspect: "2.39:1", zoom: 2 });
  expect(sanitizeEnhance({ fit: "crop", aspect: "7:1", zoom: "2" })).toEqual(DEFAULT_ENHANCE);
});
