import {
  BUILT_IN_PRESETS, ENHANCE_CONTROLS, ENHANCE_GROUPS, isFrameKey,
  type EnhanceControl, type EnhanceKey, type EnhanceSettings, type PipelineProblem, type PlayerCapabilities, type RangeControl,
} from "@maggi-stream/core";
import type { Locale } from "../../i18n/locale.ts";

export type EnhanceValue = EnhanceSettings[EnhanceKey];

/** Controls of a group that exist on this player. Desktop-only ones are left out on the web. */
export function visibleGroups({ target }: PlayerCapabilities) {
  return ENHANCE_GROUPS.map((group) => ({
    ...group,
    controls: ENHANCE_CONTROLS.filter((control) => control.group === group.id && control.targets.includes(target)),
  })).filter((group) => group.controls.length > 0);
}

/** Why something has no effect right now. The UI has a text for every reason. */
export type DisabledReason =
  | PipelineProblem | "needs-custom" | "needs-custom-or-rtx" | "stretched" | "no-custom" | "needs-sharpen" | "needs-grain" | "no-rtx" | "no-hdr" | "no-compare";

/** Why the custom pipeline cannot run, or `null` if it can. */
export function customEngineProblem(capabilities: PlayerCapabilities): DisabledReason | null {
  if (capabilities.customPipeline) return null;
  return capabilities.customPipelineReason ?? "no-custom";
}

/** Why a control has no effect right now, or `null` if it has one. */
export function disabledReason(
  key: EnhanceKey, settings: EnhanceSettings, capabilities: PlayerCapabilities,
): DisabledReason | null {
  // The framing is no enhancement, so it does not depend on an engine.
  if (isFrameKey(key)) return key === "aspect" && settings.fit === "stretch" ? "stretched" : null;
  switch (key) {
    case "engine":
      return customEngineProblem(capabilities);
    case "rtxSuperResolution":
      return capabilities.rtxSuperResolution ? null : "no-rtx";
    case "rtxHdr":
      return capabilities.rtxHdr ? null : "no-hdr";
    case "targetResolution":
      if (!capabilities.rtxSuperResolution) break;
      return settings.engine === "custom" || settings.rtxSuperResolution ? null : "needs-custom-or-rtx";
  }
  const problem = customEngineProblem(capabilities) ?? (settings.engine === "native" ? "needs-custom" : null);
  if (problem) return problem;
  switch (key) {
    case "sharpenRadius":
      return settings.sharpen === 0 ? "needs-sharpen" : null;
    case "grainSize":
    case "grainColor":
    case "grainShadows":
      return settings.grain === 0 ? "needs-grain" : null;
    default:
      return null;
  }
}

/** A reason that applies to a whole group, so that it has to be shown only once. */
export function sharedReason(
  controls: readonly EnhanceControl[], settings: EnhanceSettings, capabilities: PlayerCapabilities,
): DisabledReason | null {
  const reasons = new Set(controls.map(({ key }) => disabledReason(key, settings, capabilities)));
  const [only] = reasons;
  return reasons.size === 1 && only ? only : null;
}

/** Why there can be no comparison on this device, whatever the settings are. */
export function compareReason(capabilities: PlayerCapabilities): DisabledReason | null {
  return customEngineProblem(capabilities) ?? (capabilities.compare ? null : "no-compare");
}

const decimals = (step: number) => String(step).split(".")[1]?.length ?? 0;

/** Clamps to the range and snaps to the step. */
export function snap({ min, max, step }: RangeControl, value: number): number {
  const steps = Math.round((value - min) / step);
  return Number(Math.min(max, Math.max(min, min + steps * step)).toFixed(decimals(step)));
}

/** Evenly spread values for the context menu, always including the current one. */
export function rangeStops(control: RangeControl, current: number): number[] {
  const count = 5;
  const stops = Array.from({ length: count }, (_, index) =>
    snap(control, control.min + ((control.max - control.min) * index) / (count - 1)),
  );
  return [...new Set([...stops, current])].sort((a, b) => a - b);
}

export function formatValue(control: EnhanceControl, value: EnhanceValue, { t, format, pictureText }: Locale): string {
  if (control.type === "select") return pictureText.option(control.key, String(value))?.label ?? String(value);
  if (control.type === "toggle") return value ? t.common.on : t.common.off;
  const number = format.number(Number(value));
  return control.unit ? `${number} ${control.unit}` : number;
}

/** Turned on for a comparison when the picture is not enhanced yet. */
export const comparePreset = BUILT_IN_PRESETS.find((preset) => preset.id === "balanced");
