import {
  BUILT_IN_PRESETS, ENHANCE_CONTROLS, isFrameKey, withFraming,
  type EnhancePreset, type EnhanceSettings, type PresetSettings,
} from "@maggi-stream/core";
import { DEFAULT_SETTINGS, MAX_OVERRIDES, ownPreset, parsePresetName, type AppSettings, type Picture } from "../settings/schema.ts";
import { settingsStore, useSettings } from "../settings/store.ts";

/** What a change is remembered for. */
export type PictureScope = "title" | "series" | "everywhere";

export interface PictureTarget {
  itemId: string;
  seriesId: string | null;
}

export function resolveScope(settings: AppSettings, target: PictureTarget): PictureScope {
  if (settings.titlePictures[target.itemId]) return "title";
  if (target.seriesId && settings.seriesPictures[target.seriesId]) return "series";
  return "everywhere";
}

export function resolvePicture(settings: AppSettings, target: PictureTarget): Picture {
  return (
    settings.titlePictures[target.itemId] ??
    (target.seriesId ? settings.seriesPictures[target.seriesId] : undefined) ??
    settings.picture
  );
}

function without(pictures: Record<string, Picture>, id: string): Record<string, Picture> {
  const { [id]: _removed, ...rest } = pictures;
  return rest;
}

/** Puts the entry last, so that the oldest ones are dropped at the limit. */
function withPicture(pictures: Record<string, Picture>, id: string, picture: Picture): Record<string, Picture> {
  return Object.fromEntries([...Object.entries(without(pictures, id)), [id, picture] as const].slice(-MAX_OVERRIDES));
}

function store(settings: AppSettings, target: PictureTarget, scope: PictureScope, picture: Picture): Partial<AppSettings> {
  if (scope === "title") return { titlePictures: withPicture(settings.titlePictures, target.itemId, picture) };
  if (scope === "series" && target.seriesId) {
    return { seriesPictures: withPicture(settings.seriesPictures, target.seriesId, picture) };
  }
  return { picture };
}

export function savePicture(target: PictureTarget, picture: Picture): void {
  settingsStore.update((settings) => store(settings, target, resolveScope(settings, target), picture));
}

/** Moves the current picture to another scope and removes narrower overrides that would hide it. */
export function changeScope(target: PictureTarget, scope: PictureScope): void {
  settingsStore.update((settings) => {
    const cleaned: AppSettings = {
      ...settings,
      titlePictures: without(settings.titlePictures, target.itemId),
      seriesPictures:
        scope === "everywhere" && target.seriesId
          ? without(settings.seriesPictures, target.seriesId)
          : settings.seriesPictures,
    };
    return { ...cleaned, ...store(cleaned, target, scope, resolvePicture(settings, target)) };
  });
}

export function saveDefaultPicture(picture: Picture): void {
  settingsStore.update(() => ({ picture }));
}

/** Compares what a preset decides. The framing may differ. */
export function samePicture(a: PresetSettings, b: PresetSettings): boolean {
  return ENHANCE_CONTROLS.every(({ key }) => isFrameKey(key) || a[key] === b[key]);
}

/** The picture after choosing a preset. The framing stays, because it belongs to the film. */
export const pictureOf = (preset: EnhancePreset, current: EnhanceSettings): Picture =>
  ({ presetId: preset.id, settings: withFraming(preset.settings, current) });

/** Back to the file as it is, including its framing. */
export function resetPicture(target: PictureTarget): void {
  savePicture(target, DEFAULT_SETTINGS.picture);
}

export function useOwnPresets(): EnhancePreset[] {
  return useSettings((settings) => settings.ownPresets);
}

export function findPreset(own: readonly EnhancePreset[], id: string | null): EnhancePreset | undefined {
  return [...BUILT_IN_PRESETS, ...own].find((preset) => preset.id === id);
}

/** Returns the new preset, or `null` when the name is empty. */
export function createPreset(name: string, settings: PresetSettings): EnhancePreset | null {
  const validName = parsePresetName(name);
  if (!validName) return null;
  const preset = ownPreset(crypto.randomUUID(), validName, settings);
  addPresets([preset]);
  return preset;
}

export function addPresets(presets: readonly EnhancePreset[]): void {
  settingsStore.update(({ ownPresets }) => ({ ownPresets: [...ownPresets, ...presets] }));
}

export function changePreset(id: string, change: Partial<Pick<EnhancePreset, "name" | "settings">>): void {
  settingsStore.update(({ ownPresets }) => ({
    ownPresets: ownPresets.map((preset) => (preset.id === id ? { ...preset, ...change } : preset)),
  }));
}

export function deletePreset(id: string): void {
  settingsStore.update(({ ownPresets }) => ({ ownPresets: ownPresets.filter((preset) => preset.id !== id) }));
}
