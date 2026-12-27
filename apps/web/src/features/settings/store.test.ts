import { BUILT_IN_PRESETS, DEFAULT_ENHANCE } from "@maggi-stream/core";
import { beforeEach, describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS, MAX_OVERRIDES, ownPreset, parseSettings } from "./schema.ts";
import { createSettingsStore, STORAGE_KEY } from "./store.ts";

beforeEach(() => localStorage.clear());

describe("parseSettings", () => {
  it.each([null, 1, "x", [], {}, { version: 2, volume: 0.2 }])("starts fresh for %j", (input) => {
    expect(parseSettings(input)).toEqual(DEFAULT_SETTINGS);
  });

  it("repairs invalid fields and keeps valid ones", () => {
    const parsed = parseSettings({
      version: 1,
      volume: 7,
      muted: true,
      picture: { presetId: 3, settings: { sharpen: 900, upscaler: "nope" } },
      playback: { audioLanguage: "ger", subtitleLanguage: "<b>", subtitleScale: 40, preloadEpisodes: 7, preloadGigabytes: 50, maxBitrate: -1, autoplayNext: false },
    });
    expect(parsed.volume).toBe(1);
    expect(parsed.muted).toBe(true);
    expect(parsed.picture).toEqual({ presetId: null, settings: { ...DEFAULT_ENHANCE, sharpen: 100 } });
    expect(parsed.playback).toEqual({
      audioLanguage: "ger", subtitleLanguage: null, subtitleScale: 1, maxBitrate: null, autoplayNext: false,
      preloadEpisodes: 0, preloadGigabytes: 50,
    });
  });

  it("drops own presets that are broken or pose as built-in ones", () => {
    const good = ownPreset("mine", "Mine", { ...DEFAULT_ENHANCE });
    const { ownPresets } = parseSettings({
      version: 1, ownPresets: [good, { ...good, id: BUILT_IN_PRESETS[0]?.id }, { id: "x", name: "  " }, null],
    });
    expect(ownPresets).toEqual([good]);
  });

  it("converts the render scale of older versions everywhere", () => {
    const sharp = BUILT_IN_PRESETS.find(({ id }) => id === "sharp")!;
    const { targetResolution: _, ...old } = { ...DEFAULT_ENHANCE, ...sharp.settings, renderScale: 1.5 };
    const parsed = parseSettings({
      version: 1,
      picture: { presetId: "sharp", settings: old },
      titlePictures: { a: { presetId: null, settings: { ...old, renderScale: 0.75 } } },
      seriesPictures: { b: { presetId: null, settings: { ...old, renderScale: 1 } } },
      ownPresets: [{ id: "mine", name: "Mine", settings: { ...old, renderScale: 2 } }],
    });
    // An untouched preset stays untouched.
    expect(parsed.picture.settings).toEqual({ ...DEFAULT_ENHANCE, ...sharp.settings });
    expect(parsed.titlePictures["a"]?.settings.targetResolution).toBe("1080p");
    expect(parsed.seriesPictures["b"]?.settings.targetResolution).toBe("auto");
    expect(parsed.ownPresets[0]?.settings.targetResolution).toBe("4k");
    expect(JSON.stringify(parsed)).not.toContain("renderScale");
  });

  it("limits the number of remembered titles", () => {
    const titlePictures = Object.fromEntries(Array.from({ length: MAX_OVERRIDES + 5 }, (_, index) => [`id-${index}`, {}]));
    const parsed = parseSettings({ version: 1, titlePictures });
    expect(Object.keys(parsed.titlePictures)).toHaveLength(MAX_OVERRIDES);
    expect(parsed.titlePictures["id-0"]).toBeUndefined();
  });
});

describe("createSettingsStore", () => {
  it("keeps changes for the next visit", () => {
    createSettingsStore(localStorage).update(() => ({ volume: 0.4 }));
    expect(createSettingsStore(localStorage).get().volume).toBe(0.4);
  });

  it("survives broken storage content", () => {
    localStorage.setItem(STORAGE_KEY, "{oops");
    expect(createSettingsStore(localStorage).get()).toEqual(DEFAULT_SETTINGS);
  });

  it("takes over changes from another tab", () => {
    const store = createSettingsStore(localStorage);
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ ...DEFAULT_SETTINGS, volume: 0.1 }));
    window.dispatchEvent(new StorageEvent("storage", { key: STORAGE_KEY, storageArea: localStorage }));
    expect(store.get().volume).toBe(0.1);
  });
});
