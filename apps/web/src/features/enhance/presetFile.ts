import {
  ENHANCE_CONTROLS, isFrameKey, presetSettings, sanitizeEnhance, type EnhancePreset, type PresetSettings,
} from "@maggi-stream/core";
import { asFields, MAX_OWN_PRESETS, ownPreset, parsePresetName } from "../settings/schema.ts";

const FORMAT = "maggi-stream-presets";
const MAX_FILE_BYTES = 512 * 1024;

export type PresetFileProblem =
  | "unreadable" | "no-json" | "other-content" | "newer-version" | "too-many" | "no-presets" | "too-large";

/** Why a file was not imported. The UI has a text for every problem. */
export class PresetFileError extends Error {
  readonly problem: PresetFileProblem;

  constructor(problem: PresetFileProblem) {
    super(problem);
    this.name = "PresetFileError";
    this.problem = problem;
  }
}

type NamedSettings = Pick<EnhancePreset, "name" | "settings">;

/** The format of exported files and of "Copy settings". Holds no framing, like every preset. */
export function serializePresets(presets: readonly NamedSettings[]): string {
  return JSON.stringify(
    { format: FORMAT, version: 1, presets: presets.map(({ name, settings }) => ({ name, settings: presetSettings(settings) })) },
    null,
    2,
  );
}

const hasKnownSetting = (settings: Record<string, unknown>) =>
  ENHANCE_CONTROLS.some(({ key }) => !isFrameKey(key) && key in settings) || "renderScale" in settings;

/** Throws a `PresetFileError`. */
export function parsePresetFile(text: string): EnhancePreset[] {
  let input: unknown;
  try {
    input = JSON.parse(text);
  } catch {
    throw new PresetFileError("no-json");
  }
  const { format, version, presets } = asFields(input);
  if (format !== FORMAT || !Array.isArray(presets)) throw new PresetFileError("other-content");
  if (version !== 1) throw new PresetFileError("newer-version");
  if (presets.length > MAX_OWN_PRESETS) throw new PresetFileError("too-many");

  const valid = presets.flatMap((entry) => {
    const { name, settings } = asFields(entry);
    const validName = parsePresetName(name);
    const values = asFields(settings);
    return validName && hasKnownSetting(values)
      ? [ownPreset(crypto.randomUUID(), validName, sanitizeEnhance(values))]
      : [];
  });
  if (valid.length === 0) throw new PresetFileError("no-presets");
  return valid;
}

export async function readPresetFile(file: File): Promise<EnhancePreset[]> {
  if (file.size > MAX_FILE_BYTES) throw new PresetFileError("too-large");
  return parsePresetFile(await file.text());
}

export function downloadPresets(presets: readonly EnhancePreset[]): void {
  const url = URL.createObjectURL(new Blob([serializePresets(presets)], { type: "application/json" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = presets.length === 1 && presets[0] ? `${fileName(presets[0].name)}.json` : "maggi-stream-presets.json";
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

const fileName = (name: string) => name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "preset";

export const copySettings = (name: string, settings: PresetSettings): Promise<void> =>
  navigator.clipboard.writeText(serializePresets([{ name, settings }]));
