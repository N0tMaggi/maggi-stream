import { expect, it } from "vitest";
import { BUILT_IN_PRESETS } from "./enhance.ts";
import { PICTURE_TEXT_DE } from "./enhance-text.de.ts";

it("names every built-in preset in German", () => {
  expect(Object.keys(PICTURE_TEXT_DE.presets)).toEqual(BUILT_IN_PRESETS.map(({ id }) => id));
});
