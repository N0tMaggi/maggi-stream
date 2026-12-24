import { DEFAULT_ENHANCE, presetSettings } from "@maggi-stream/core";
import { expect, it } from "vitest";
import { parsePresetFile, readPresetFile, serializePresets } from "./presetFile.ts";

const file = (presets: unknown, extra = {}) =>
  JSON.stringify({ format: "maggi-stream-presets", version: 1, presets, ...extra });

it("reads what it has written", () => {
  const settings = presetSettings({ ...DEFAULT_ENHANCE, engine: "custom", sharpen: 42 });
  const [preset] = parsePresetFile(serializePresets([{ name: "Mine", settings }]));
  expect(preset).toMatchObject({ name: "Mine", builtIn: false, settings });
});

it("clamps values, ignores unknown keys and shortens names", () => {
  const [preset] = parsePresetFile(file([{ name: "x".repeat(200), settings: { grain: 1e9, script: "<script>" } }]));
  expect(preset?.settings).toEqual(presetSettings({ ...DEFAULT_ENHANCE, grain: 100 }));
  expect(preset?.name).toHaveLength(40);
});

it("converts the render scale in files of older versions", () => {
  const targets = parsePresetFile(file([
    { name: "A", settings: { engine: "custom", renderScale: 2 } }, { name: "B", settings: { renderScale: 0.5 } },
  ])).map(({ settings }) => settings.targetResolution);
  expect(targets).toEqual(["4k", "1080p"]);
});

it("neither writes nor reads the framing", () => {
  const settings = { ...DEFAULT_ENHANCE, zoom: 1.5 };
  expect(serializePresets([{ name: "Mine", settings }])).not.toContain("zoom");
  const [preset] = parsePresetFile(file([{ name: "A", settings: { zoom: 1.5, grain: 5 } }]));
  expect(preset?.settings).toEqual(presetSettings({ ...DEFAULT_ENHANCE, grain: 5 }));
  expect(() => parsePresetFile(file([{ name: "A", settings: { zoom: 1.5 } }]))).toThrow("no-presets");
});

it.each([
  ["no JSON", "{", "no-json"],
  ["another file", "{}", "other-content"],
  ["a newer version", file([], { version: 2 }), "newer-version"],
  ["entries without known settings", file([{ name: "A", settings: { foo: 1 } }, 7]), "no-presets"],
  ["too many presets", file(Array.from({ length: 101 }, () => ({}))), "too-many"],
])("rejects %s", (_name, text, message) => {
  expect(() => parsePresetFile(text)).toThrow(message);
});

it("rejects oversized files without reading them", async () => {
  await expect(readPresetFile(new File(["x".repeat(600 * 1024)], "a.json"))).rejects.toThrow("too-large");
});
