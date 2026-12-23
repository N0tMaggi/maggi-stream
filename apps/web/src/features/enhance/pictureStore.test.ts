import { BUILT_IN_PRESETS, DEFAULT_ENHANCE } from "@maggi-stream/core";
import { expect, it } from "vitest";
import { settingsStore } from "../settings/store.ts";
import {
  changeScope, createPreset, pictureOf, resetPicture, resolvePicture, resolveScope, samePicture, savePicture,
} from "./pictureStore.ts";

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

const FRAMED = { ...DEFAULT_ENHANCE, fit: "fill", aspect: "4:3", zoom: 1.2 } as const;
const SHARP = BUILT_IN_PRESETS.find(({ id }) => id === "sharp")!;

it("keeps the framing when a preset is chosen, and the preset when the framing changes", () => {
  const { settings } = pictureOf(SHARP, FRAMED);
  expect(settings).toMatchObject({ sharpen: 60, fit: "fill", aspect: "4:3", zoom: 1.2 });
  expect(samePicture(SHARP.settings, settings)).toBe(true);
  expect(samePicture(SHARP.settings, { ...settings, sharpen: 61 })).toBe(false);
});

it("saves own presets without the framing", () => {
  expect(createPreset("Mine", FRAMED)?.settings).not.toHaveProperty("zoom");
});

it("remembers the framing for one title and resets it with the picture", () => {
  changeScope(OTHER, "title");
  savePicture(OTHER, pictureOf(SHARP, FRAMED));
  expect(resolvePicture(settingsStore.get(), OTHER).settings.fit).toBe("fill");
  expect(resolvePicture(settingsStore.get(), EPISODE).settings.fit).toBe("fit");

  resetPicture(OTHER);
  expect(resolvePicture(settingsStore.get(), OTHER)).toEqual({ presetId: "original", settings: DEFAULT_ENHANCE });
  expect(resolveScope(settingsStore.get(), OTHER)).toBe("title");
});
