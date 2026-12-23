import {
  BUILT_IN_PRESETS, ENHANCE_CONTROLS, ENHANCE_GROUPS, type EnhanceGroup, type EnhanceKey, type EnhancePreset,
} from "./enhance.ts";
import { ENHANCE_HELP, GROUP_HELP, optionHelp } from "./enhance-help.ts";
import { PICTURE_TEXT_DE, type PictureText } from "./enhance-text.de.ts";

export type Language = "en" | "de";

/** English comes from the tables next to the settings themselves. */
const PICTURE_TEXT_EN = {
  groups: Object.fromEntries(ENHANCE_GROUPS.map(({ id, label }) => [id, { label, help: GROUP_HELP[id] }])),
  controls: Object.fromEntries(
    ENHANCE_CONTROLS.map(({ key, label, description }) => [key, { label, description, help: ENHANCE_HELP[key] }]),
  ),
  options: Object.fromEntries(
    ENHANCE_CONTROLS.flatMap((control) => control.type === "select"
      ? [[control.key, Object.fromEntries(
        control.options.map(({ value, label }) => [value, { label, help: optionHelp(control.key, value) ?? "" }]),
      )]]
      : []),
  ),
  presets: Object.fromEntries(BUILT_IN_PRESETS.map(({ id, name, description }) => [id, { name, description }])),
} as unknown as PictureText;

const TEXT: Readonly<Record<Language, PictureText>> = { en: PICTURE_TEXT_EN, de: PICTURE_TEXT_DE };

type OptionText = Readonly<Record<string, { label: string; help: string }>>;

/** Looks up everything a user reads about the picture settings. */
export interface PictureTexts {
  group(id: EnhanceGroup): { label: string; help: string };
  control(key: EnhanceKey): { label: string; description: string; help: string };
  /** `null` for settings without choices and for unknown values. */
  option(key: EnhanceKey, value: string): { label: string; help: string } | null;
  /** Presets of the user keep the name they were given and have no description. */
  preset(preset: Pick<EnhancePreset, "id" | "name" | "builtIn">): { name: string; description: string | null };
}

export function pictureTexts(language: Language): PictureTexts {
  const { groups, controls, options, presets } = TEXT[language];
  const optionsByKey: Readonly<Partial<Record<EnhanceKey, OptionText>>> = options;
  return {
    group: (id) => groups[id],
    control: (key) => controls[key],
    option: (key, value) => optionsByKey[key]?.[value] ?? null,
    preset: ({ id, name, builtIn }) => (builtIn && presets[id]) || { name, description: null },
  };
}
