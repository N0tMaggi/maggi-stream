import {
  ENHANCE_CONTROLS, isFrameKey, presetSettings, sanitizeEnhance, type EnhancePreset, type PresetSettings,
} from "@maggi-stream/core";
import { asFields, MAX_OWN_PRESETS, ownPreset, parsePresetName } from "../settings/schema.ts";

const FORMAT = "maggi-stream-presets";
const MAX_FILE_BYTES = 512 * 1024;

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
  ENHANCE_CONTROLS.some(({ key }) => !isFrameKey(key) && key in settings);

/** Throws an `Error` whose message can be shown as it is. */
export function parsePresetFile(text: string): EnhancePreset[] {
  let input: unknown;
  try {
    input = JSON.parse(text);
  } catch {
    throw new Error("This file is not valid JSON.");
  }
  const { format, version, presets } = asFields(input);
  if (format !== FORMAT || !Array.isArray(presets)) throw new Error("This file does not contain maggi-stream presets.");
  if (version !== 1) throw new Error("This file comes from a newer version of maggi-stream.");
  if (presets.length > MAX_OWN_PRESETS) throw new Error(`A file can hold at most ${MAX_OWN_PRESETS} presets.`);

  const valid = presets.flatMap((entry) => {
    const { name, settings } = asFields(entry);
    const validName = parsePresetName(name);
    const values = asFields(settings);
    return validName && hasKnownSetting(values)
      ? [ownPreset(crypto.randomUUID(), validName, sanitizeEnhance(values))]
      : [];
  });
  if (valid.length === 0) throw new Error("This file does not contain usable presets.");
  return valid;
}

export async function readPresetFile(file: File): Promise<EnhancePreset[]> {
  if (file.size > MAX_FILE_BYTES) throw new Error("This file is too large for a preset file.");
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
