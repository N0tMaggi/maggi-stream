import { DEFAULT_ENHANCE } from "@maggi-stream/core";
import { expect, it } from "vitest";
import { settingsStore } from "../settings/store.ts";
import { changeScope, resolvePicture, resolveScope, savePicture } from "./pictureStore.ts";

const EPISODE = { itemId: "e1", seriesId: "s1" };
const SIBLING = { itemId: "e2", seriesId: "s1" };
const OTHER = { itemId: "m1", seriesId: null };
const picture = (sharpen: number) => ({ presetId: null, settings: { ...DEFAULT_ENHANCE, sharpen } });
const sharpen = (target: typeof EPISODE | typeof OTHER) => resolvePicture(settingsStore.get(), target).settings.sharpen;

it("remembers a picture for a title, a series or everything", () => {
  savePicture(EPISODE, picture(10));
  expect(sharpen(OTHER)).toBe(10);

  changeScope(EPISODE, "series");
  savePicture(EPISODE, picture(20));
  expect([sharpen(EPISODE), sharpen(SIBLING), sharpen(OTHER)]).toEqual([20, 20, 10]);

  changeScope(EPISODE, "title");
  savePicture(EPISODE, picture(30));
  expect([sharpen(EPISODE), sharpen(SIBLING), sharpen(OTHER)]).toEqual([30, 20, 10]);
});

it("removes narrower overrides when the scope gets wider", () => {
  changeScope(EPISODE, "title");
  savePicture(EPISODE, picture(30));
  changeScope(EPISODE, "everywhere");
  expect(resolveScope(settingsStore.get(), EPISODE)).toBe("everywhere");
  expect(sharpen(OTHER)).toBe(30);
});
