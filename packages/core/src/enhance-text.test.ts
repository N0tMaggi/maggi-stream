import { expect, it } from "vitest";
import { BUILT_IN_PRESETS, ENHANCE_CONTROLS } from "./enhance.ts";
import { PICTURE_TEXT_DE } from "./enhance-text.de.ts";
import { pictureTexts } from "./enhance-text.ts";

it("names every built-in preset in German", () => {
  expect(Object.keys(PICTURE_TEXT_DE.presets)).toEqual(BUILT_IN_PRESETS.map(({ id }) => id));
});

it.each(["en", "de"] as const)("explains every setting and choice in %s", (language) => {
  const texts = pictureTexts(language);
  for (const control of ENHANCE_CONTROLS) {
    expect(texts.group(control.group).help).toBeTruthy();
    expect(Object.values(texts.control(control.key)).every(Boolean)).toBe(true);
    if (control.type !== "select") continue;
    for (const { value } of control.options) expect(texts.option(control.key, value)?.help).toBeTruthy();
  }
});

it("keeps the names of own presets", () => {
  const own = { id: "sharp", name: "My film", builtIn: false };
  expect(pictureTexts("de").preset(own)).toEqual({ name: "My film", description: null });
  expect(pictureTexts("de").preset({ ...own, builtIn: true }).name).toBe("Scharf");
});
