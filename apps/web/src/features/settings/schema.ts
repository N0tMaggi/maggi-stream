import {
  BUILT_IN_PRESETS, DEFAULT_ENHANCE, presetSettings, sanitizeEnhance,
  type EnhancePreset, type EnhanceSettings, type Language, type PresetSettings,
} from "@maggi-stream/core";

/** A picture as it is remembered: the values and the preset they started from. */
export interface Picture {
  presetId: string | null;
  settings: EnhanceSettings;
}

export interface PlaybackDefaults {
  /** Language code from `languages.ts`, `null` keeps the choice of the file. */
  audioLanguage: string | null;
  subtitleLanguage: string | "off" | null;
  /** One of `SUBTITLE_SCALES`, 1 is normal. */
  subtitleScale: number;
  autoplayNext: boolean;
  /** One of `PRELOAD_EPISODES`. Both only have an effect where the platform has `preload`. */
  preloadEpisodes: number;
  /** One of `PRELOAD_GIGABYTES`. */
  preloadGigabytes: number;
  /** Bits per second, `null` means original quality. */
  maxBitrate: number | null;
}

/** `system` follows the browser or Windows. */
export type LanguageSetting = Language | "system";

export interface AppSettings {
  version: 1;
  language: LanguageSetting;
  /** Used for everything without an override below. */
  picture: Picture;
  /** Overrides by item id and by series id. Newest entry last. */
  titlePictures: Record<string, Picture>;
  seriesPictures: Record<string, Picture>;
  ownPresets: EnhancePreset[];
  playback: PlaybackDefaults;
  /** Last language that subtitles were searched in. */
  subtitleSearchLanguage: string | null;
  volume: number;
  muted: boolean;
  sidebarCollapsed: boolean;
  /** Only has an effect where the platform has `updates`. */
  checkForUpdates: boolean;
}

export const SUBTITLE_SCALES: readonly number[] = [0.75, 1, 1.3, 1.6];
export const PRELOAD_EPISODES: readonly number[] = [0, 1, 2, 3];
export const PRELOAD_GIGABYTES: readonly number[] = [10, 20, 50, 100, 200];

export const MAX_OVERRIDES = 500;
export const MAX_OWN_PRESETS = 100;
export const MAX_PRESET_NAME = 40;

export const DEFAULT_SETTINGS: Readonly<AppSettings> = Object.freeze({
  version: 1,
  language: "system",
  picture: { presetId: "original", settings: { ...DEFAULT_ENHANCE } },
  titlePictures: {},
  seriesPictures: {},
  ownPresets: [],
  playback: {
    audioLanguage: null, subtitleLanguage: null, subtitleScale: 1, autoplayNext: true, preloadEpisodes: 0, preloadGigabytes: 20,
    maxBitrate: null,
  },
  subtitleSearchLanguage: null,
  volume: 1,
  muted: false,
  sidebarCollapsed: false,
  checkForUpdates: true,
});

type Fields = Record<string, unknown>;

export function asFields(input: unknown): Fields {
  return typeof input === "object" && input !== null && !Array.isArray(input) ? (input as Fields) : {};
}

const bool = (value: unknown, fallback: boolean) => (typeof value === "boolean" ? value : fallback);
const trackLanguage = (value: unknown) => (typeof value === "string" && /^[a-z]{3}$/.test(value) ? value : null);

function parsePicture(input: unknown): Picture {
  const { presetId, settings } = asFields(input);
  return { presetId: typeof presetId === "string" ? presetId : null, settings: sanitizeEnhance(settings) };
}

function parsePictures(input: unknown): Record<string, Picture> {
  return Object.fromEntries(
    Object.entries(asFields(input)).slice(-MAX_OVERRIDES).map(([id, picture]) => [id, parsePicture(picture)]),
  );
}

export function parsePresetName(input: unknown): string | null {
  return (typeof input === "string" && input.trim().slice(0, MAX_PRESET_NAME)) || null;
}

function parseOwnPresets(input: unknown): EnhancePreset[] {
  if (!Array.isArray(input)) return [];
  return input.slice(0, MAX_OWN_PRESETS).flatMap((entry) => {
    const { id, name, settings } = asFields(entry);
    const validName = parsePresetName(name);
    if (typeof id !== "string" || !validName || BUILT_IN_PRESETS.some((preset) => preset.id === id)) return [];
    return [ownPreset(id, validName, sanitizeEnhance(settings))];
  });
}

export function ownPreset(id: string, name: string, settings: PresetSettings): EnhancePreset {
  return { id, name, description: "", builtIn: false, settings: presetSettings(settings) };
}

function parsePlayback(input: unknown): PlaybackDefaults {
  const {
    audioLanguage, subtitleLanguage, subtitleScale, autoplayNext, preloadEpisodes, preloadGigabytes, maxBitrate,
  } = asFields(input);
  return {
    audioLanguage: trackLanguage(audioLanguage),
    subtitleLanguage: subtitleLanguage === "off" ? "off" : trackLanguage(subtitleLanguage),
    subtitleScale: SUBTITLE_SCALES.find((scale) => scale === subtitleScale) ?? 1,
    autoplayNext: bool(autoplayNext, true),
    preloadEpisodes: PRELOAD_EPISODES.find((count) => count === preloadEpisodes) ?? 0,
    preloadGigabytes: PRELOAD_GIGABYTES.find((size) => size === preloadGigabytes) ?? 20,
    maxBitrate: typeof maxBitrate === "number" && Number.isFinite(maxBitrate) && maxBitrate > 0 ? maxBitrate : null,
  };
}

/** Turns whatever is in storage into valid settings. Unknown versions start fresh. */
export function parseSettings(input: unknown): AppSettings {
  const source = asFields(input);
  if (source.version !== 1) return { ...DEFAULT_SETTINGS };
  return {
    version: 1,
    language: source.language === "en" || source.language === "de" ? source.language : "system",
    picture: source.picture === undefined ? DEFAULT_SETTINGS.picture : parsePicture(source.picture),
    titlePictures: parsePictures(source.titlePictures),
    seriesPictures: parsePictures(source.seriesPictures),
    ownPresets: parseOwnPresets(source.ownPresets),
    playback: parsePlayback(source.playback),
    subtitleSearchLanguage: trackLanguage(source.subtitleSearchLanguage),
    volume: typeof source.volume === "number" && source.volume >= 0 && source.volume <= 1 ? source.volume : 1,
    muted: bool(source.muted, false),
    sidebarCollapsed: bool(source.sidebarCollapsed, false),
    checkForUpdates: bool(source.checkForUpdates, true),
  };
}
