import {
  sanitizeEnhance, type EnhanceKey, type EnhancePreset, type EnhanceSettings, type PlayerCapabilities,
} from "@maggi-stream/core";
import { useMemo } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { useSettings } from "../settings/store.ts";
import type { EnhanceValue } from "./controls.ts";
import {
  changeScope, findPreset, pictureOf, resetPicture, resolvePicture, resolveScope, samePicture, savePicture, useOwnPresets,
  type PictureScope, type PictureTarget,
} from "./pictureStore.ts";

export interface PictureControls {
  settings: EnhanceSettings;
  /** The preset these settings started from. */
  preset: EnhancePreset | undefined;
  /** True when values differ from the preset. The framing does not count. */
  changed: boolean;
  /** `Sharp`, `Sharp, changed` or `Custom`. */
  label: string;
  scope: PictureScope;
  hasSeries: boolean;
  capabilities: PlayerCapabilities;
  setValue(key: EnhanceKey, value: EnhanceValue): void;
  /** Keeps the framing. */
  applyPreset(preset: EnhancePreset): void;
  /** Also resets the framing. */
  reset(): void;
  setScope(scope: PictureScope): void;
}

/** Reads and changes the remembered picture of one title. */
export function usePicture({ itemId, seriesId }: PictureTarget, capabilities: PlayerCapabilities): PictureControls {
  const { t, pictureText } = useLocale();
  const target = useMemo(() => ({ itemId, seriesId }), [itemId, seriesId]);
  const picture = useSettings((settings) => resolvePicture(settings, target));
  const scope = useSettings((settings) => resolveScope(settings, target));
  const preset = findPreset(useOwnPresets(), picture.presetId);
  const changed = preset !== undefined && !samePicture(preset.settings, picture.settings);

  const name = preset && pictureText.preset(preset).name;

  return {
    settings: picture.settings,
    preset,
    changed,
    label: name ? (changed ? t.presets.changedName(name) : name) : t.presets.custom,
    scope,
    hasSeries: seriesId !== null,
    capabilities,
    setValue: (key, value) =>
      savePicture(target, { ...picture, settings: sanitizeEnhance({ ...picture.settings, [key]: value }) }),
    applyPreset: (next) => savePicture(target, pictureOf(next, picture.settings)),
    reset: () => resetPicture(target),
    setScope: (next) => changeScope(target, next),
  };
}
