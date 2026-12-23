/**
 * Picture settings shared by the web and desktop players.
 *
 * `ENHANCE_CONTROLS` is the single source of truth: the settings panel, the
 * player's context menu, validation and the renderers all derive from it.
 */

/** Which renderer a control has an effect on. */
export type EnhanceTarget = "webgpu" | "mpv";

export interface EnhanceSettings {
  /**
   * `native`: show the decoded picture untouched, so the GPU driver may apply
   * its own video enhancement (RTX VSR, Intel VSR).
   * `custom`: run our own live pipeline.
   */
  engine: "native" | "custom";
  /** Desktop only: run RTX Video Super Resolution ahead of the pipeline. */
  rtxSuperResolution: boolean;
  /** Desktop only: RTX Video HDR (SDR to HDR). */
  rtxHdr: boolean;
  upscaler: "bilinear" | "lanczos" | "fsr" | "ai";
  /** Render size relative to the display area. Above 1 is supersampling. */
  renderScale: number;
  deblock: number;
  denoise: number;
  deband: number;
  sharpen: number;
  sharpenRadius: number;
  clarity: number;
  antiRinging: number;
  grain: number;
  grainSize: number;
  grainColor: number;
  grainShadows: number;
  brightness: number;
  contrast: number;
  saturation: number;
  gamma: number;
  temperature: number;
  vignette: number;
}

export type EnhanceKey = keyof EnhanceSettings;
export type EnhanceGroup = "engine" | "scaling" | "cleanup" | "detail" | "grain" | "color";

interface ControlBase<K extends EnhanceKey> {
  key: K;
  label: string;
  description: string;
  group: EnhanceGroup;
  targets: readonly EnhanceTarget[];
}
export interface RangeControl extends ControlBase<EnhanceKey> {
  type: "range";
  min: number;
  max: number;
  step: number;
  unit?: string;
}
export interface ToggleControl extends ControlBase<EnhanceKey> {
  type: "toggle";
}
export interface SelectControl extends ControlBase<EnhanceKey> {
  type: "select";
  options: readonly { value: string; label: string }[];
}
export type EnhanceControl = RangeControl | ToggleControl | SelectControl;

const BOTH = ["webgpu", "mpv"] as const;
const DESKTOP = ["mpv"] as const;

const range = (
  key: EnhanceKey,
  group: EnhanceGroup,
  label: string,
  description: string,
  [min, max, step]: readonly [number, number, number] = [0, 100, 1],
  unit?: string,
): RangeControl => ({
  type: "range", key, group, label, description, min, max, step, targets: BOTH,
  ...(unit ? { unit } : {}),
});

export const ENHANCE_GROUPS: readonly { id: EnhanceGroup; label: string }[] = [
  { id: "engine", label: "Engine" },
  { id: "scaling", label: "Upscaling" },
  { id: "cleanup", label: "Cleanup" },
  { id: "detail", label: "Detail" },
  { id: "grain", label: "Film grain" },
  { id: "color", label: "Color" },
];

export const ENHANCE_CONTROLS: readonly EnhanceControl[] = [
  {
    type: "select", key: "engine", group: "engine", label: "Engine", targets: BOTH,
    description: "Driver leaves the picture to your browser and GPU driver, including RTX Video. Custom runs the live pipeline below.",
    options: [{ value: "native", label: "Driver" }, { value: "custom", label: "Custom" }],
  },
  {
    type: "toggle", key: "rtxSuperResolution", group: "engine", label: "RTX Super Resolution", targets: DESKTOP,
    description: "Needs an RTX card and Super Resolution switched on in the NVIDIA app.",
  },
  {
    type: "toggle", key: "rtxHdr", group: "engine", label: "RTX HDR", targets: DESKTOP,
    description: "Converts SDR to HDR. Needs an HDR display with HDR enabled in Windows.",
  },
  {
    type: "select", key: "upscaler", group: "scaling", label: "Upscaler", targets: BOTH,
    description: "How missing pixels are filled in. Edge directed is the sharpest and the heaviest.",
    options: [
      { value: "bilinear", label: "Bilinear" },
      { value: "lanczos", label: "Lanczos" },
      { value: "fsr", label: "Edge adaptive" },
      { value: "ai", label: "Edge directed" },
    ],
  },
  range("renderScale", "scaling", "Render scale", "Above 1 renders larger than the display and scales down (supersampling).", [0.5, 2, 0.25], "×"),
  range("antiRinging", "scaling", "Anti-ringing", "Suppresses halos next to hard edges."),
  range("deblock", "cleanup", "Deblock", "Smooths the square blocks left by heavy compression."),
  range("denoise", "cleanup", "Denoise", "Removes noise. High values soften fine texture."),
  range("deband", "cleanup", "Deband", "Smooths visible steps in skies and dark gradients."),
  range("sharpen", "detail", "Sharpen", "Strengthens edges that are already there."),
  range("sharpenRadius", "detail", "Sharpen radius", "Small for fine detail, large for soft sources.", [0.5, 3, 0.1], "px"),
  range("clarity", "detail", "Clarity", "Raises local contrast in textures and faces."),
  range("grain", "grain", "Amount", "Animated film grain. Hides smoothing and banding."),
  range("grainSize", "grain", "Size", "Size of a single grain.", [0.5, 4, 0.1], "px"),
  range("grainColor", "grain", "Color", "0 is monochrome, 100 is fully colored."),
  range("grainShadows", "grain", "Shadow bias", "Moves grain from the whole picture into the shadows."),
  range("brightness", "color", "Brightness", "Shifts overall brightness.", [-50, 50, 1]),
  range("contrast", "color", "Contrast", "Spreads or compresses tones.", [-50, 50, 1]),
  range("saturation", "color", "Saturation", "Color intensity.", [-100, 100, 1]),
  range("gamma", "color", "Gamma", "Above 1 lifts the midtones.", [0.5, 2, 0.01]),
  range("temperature", "color", "Temperature", "Negative is cooler, positive is warmer.", [-100, 100, 1]),
  range("vignette", "color", "Vignette", "Darkens the corners."),
];

export const DEFAULT_ENHANCE: Readonly<EnhanceSettings> = Object.freeze({
  engine: "native",
  rtxSuperResolution: false,
  rtxHdr: false,
  upscaler: "lanczos",
  renderScale: 1,
  deblock: 0,
  denoise: 0,
  deband: 0,
  sharpen: 0,
  sharpenRadius: 1.2,
  clarity: 0,
  antiRinging: 50,
  grain: 0,
  grainSize: 1.2,
  grainColor: 0,
  grainShadows: 40,
  brightness: 0,
  contrast: 0,
  saturation: 0,
  gamma: 1,
  temperature: 0,
  vignette: 0,
});

export interface EnhancePreset {
  id: string;
  name: string;
  description: string;
  builtIn: boolean;
  settings: EnhanceSettings;
}

const preset = (
  id: string, name: string, description: string, settings: Partial<EnhanceSettings>,
): EnhancePreset => ({
  id, name, description, builtIn: true, settings: { ...DEFAULT_ENHANCE, ...settings },
});

export const BUILT_IN_PRESETS: readonly EnhancePreset[] = [
  preset("original", "Original", "The file as it is.", {}),
  preset("rtx", "RTX", "Leaves upscaling to the NVIDIA driver.", { rtxSuperResolution: true }),
  preset("balanced", "Balanced", "Light cleanup and sharpening for most films.", {
    engine: "custom", rtxSuperResolution: true, upscaler: "fsr", deblock: 25, deband: 20, sharpen: 30, clarity: 10,
  }),
  preset("sharp", "Sharp", "Supersampled and clearly sharper.", {
    engine: "custom", rtxSuperResolution: true, upscaler: "fsr", renderScale: 1.5, deblock: 25, deband: 20,
    sharpen: 60, sharpenRadius: 1.4, clarity: 25,
  }),
  preset("extreme", "Extreme", "Maximum sharpening with grain on top.", {
    engine: "custom", rtxSuperResolution: true, upscaler: "ai", renderScale: 2, deblock: 40, deband: 35,
    sharpen: 90, sharpenRadius: 1.6, clarity: 45, grain: 22,
  }),
  preset("rescue", "Low bitrate rescue", "For blocky, heavily compressed files.", {
    engine: "custom", rtxSuperResolution: true, upscaler: "fsr", deblock: 80, denoise: 30, deband: 65,
    sharpen: 40, sharpenRadius: 1.8, grain: 18,
  }),
  preset("film", "Film", "Soft cleanup with visible grain.", {
    engine: "custom", rtxSuperResolution: true, deblock: 20, deband: 30, sharpen: 20, grain: 35, grainSize: 1.6, grainShadows: 25,
  }),
  preset("anime", "Anime", "Clean lines and flat areas without banding.", {
    engine: "custom", upscaler: "ai", deblock: 35, deband: 60, sharpen: 35, antiRinging: 80,
  }),
];

/** Turns untrusted input (storage, imported file) into valid settings. */
export function sanitizeEnhance(input: unknown): EnhanceSettings {
  const source = (typeof input === "object" && input !== null ? input : {}) as Record<string, unknown>;
  const result: Record<string, unknown> = { ...DEFAULT_ENHANCE };
  for (const control of ENHANCE_CONTROLS) {
    const value = source[control.key];
    if (control.type === "range" && typeof value === "number" && Number.isFinite(value)) {
      result[control.key] = Math.min(control.max, Math.max(control.min, value));
    } else if (control.type === "toggle" && typeof value === "boolean") {
      result[control.key] = value;
    } else if (control.type === "select" && control.options.some((o) => o.value === value)) {
      result[control.key] = value;
    }
  }
  return result as unknown as EnhanceSettings;
}
