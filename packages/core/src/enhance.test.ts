import { expect, it } from "vitest";
import { BUILT_IN_PRESETS, DEFAULT_ENHANCE, ENHANCE_CONTROLS, isFrameKey, sanitizeEnhance } from "./enhance.ts";

it("treats exactly the settings of the picture format as framing", () => {
  for (const { key, group } of ENHANCE_CONTROLS) expect(isFrameKey(key)).toBe(group === "frame");
  for (const { settings } of BUILT_IN_PRESETS) expect(Object.keys(settings).some(isFrameKey)).toBe(false);
});

it("accepts only known framings", () => {
  expect(sanitizeEnhance({ fit: "fill", aspect: "2.39:1", zoom: 9 })).toMatchObject({ fit: "fill", aspect: "2.39:1", zoom: 2 });
  expect(sanitizeEnhance({ fit: "crop", aspect: "7:1", zoom: "2" })).toEqual(DEFAULT_ENHANCE);
});
