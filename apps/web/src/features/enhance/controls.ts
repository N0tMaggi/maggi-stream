import {
  ENHANCE_CONTROLS, ENHANCE_GROUPS, isFrameKey,
  type EnhanceControl, type EnhanceKey, type EnhanceSettings, type PlayerCapabilities, type RangeControl,
} from "@maggi-stream/core";

export type EnhanceValue = EnhanceSettings[EnhanceKey];

/** Controls of a group that exist on this player. Desktop-only ones are left out on the web. */
export function visibleGroups({ target }: PlayerCapabilities) {
  return ENHANCE_GROUPS.map((group) => ({
    ...group,
    controls: ENHANCE_CONTROLS.filter((control) => control.group === group.id && control.targets.includes(target)),
  })).filter((group) => group.controls.length > 0);
}

const NEEDS_CUSTOM = "Works with the Custom engine.";

/** Why the custom pipeline cannot run, or `null` if it can. */
export function customEngineProblem(capabilities: PlayerCapabilities): string | null {
  if (capabilities.customPipeline) return null;
  return capabilities.customPipelineReason ?? "The Custom engine cannot run on this device.";
}

/** Why a control has no effect right now, or `null` if it has one. */
export function disabledReason(
  key: EnhanceKey, settings: EnhanceSettings, capabilities: PlayerCapabilities,
): string | null {
  // The framing is no enhancement, so it does not depend on an engine.
  if (isFrameKey(key)) {
    return key === "aspect" && settings.fit === "stretch" ? "Has no effect while Framing is set to Stretch." : null;
  }
  switch (key) {
    case "engine":
      return customEngineProblem(capabilities);
    case "rtxSuperResolution":
      return capabilities.rtxSuperResolution ? null : "RTX Super Resolution is not available on this device.";
    case "rtxHdr":
      return capabilities.rtxHdr ? null : "RTX HDR is not available on this device or display.";
  }
  const problem = customEngineProblem(capabilities) ?? (settings.engine === "native" ? NEEDS_CUSTOM : null);
  if (problem) return problem;
  switch (key) {
    case "sharpenRadius":
      return settings.sharpen === 0 ? "Has an effect once Sharpen is above 0." : null;
    case "grainSize":
    case "grainColor":
    case "grainShadows":
      return settings.grain === 0 ? "Has an effect once Amount is above 0." : null;
    default:
      return null;
  }
}

/** A reason that applies to a whole group, so that it has to be shown only once. */
export function sharedReason(
  controls: readonly EnhanceControl[], settings: EnhanceSettings, capabilities: PlayerCapabilities,
): string | null {
  const reasons = new Set(controls.map(({ key }) => disabledReason(key, settings, capabilities)));
  const [only] = reasons;
  return reasons.size === 1 && only ? only : null;
}

export function compareReason(settings: EnhanceSettings, capabilities: PlayerCapabilities): string | null {
  if (settings.engine === "native") return customEngineProblem(capabilities) ?? NEEDS_CUSTOM;
  return capabilities.compare ? null : "Compare is not available on this device.";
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

export function formatValue(control: EnhanceControl, value: EnhanceValue): string {
  if (control.type === "select") return control.options.find((option) => option.value === value)?.label ?? String(value);
  if (control.type === "toggle") return value ? "On" : "Off";
  return control.unit ? `${value} ${control.unit}` : String(value);
}
