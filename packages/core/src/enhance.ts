/**
 * Picture settings shared by the web and desktop players.
 *
 * `ENHANCE_CONTROLS` is the single source of truth: the settings panel, the
 * player's context menu, validation and the renderers all derive from it.
 */

/** Which renderer a control has an effect on. */
export type EnhanceTarget = "webgpu" | "mpv";

/** How the picture sits on the screen. Belongs to the film, not to a preset. */
export interface FrameSettings {
  fit: "fit" | "fill" | "stretch";
  /** Shape of the whole picture as width:height, `file` for the one the file asks for. */
  aspect: "file" | "4:3" | "5:4" | "16:9" | "1.85:1" | "2.39:1";
  /** Enlarges around the centre, so that bars inside the file can be cut off. */
  zoom: number;
}

export interface EnhanceSettings extends FrameSettings {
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
  /** What the picture is calculated in, `auto` for its size on screen. */
  targetResolution: "auto" | "1080p" | "1440p" | "4k";
  upscaler: "bilinear" | "lanczos" | "fsr" | "ai";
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
export type FrameKey = keyof FrameSettings;
/** What a preset decides: everything except the framing. */
export type PresetSettings = Omit<EnhanceSettings, FrameKey>;
export type EnhanceGroup = "frame" | "engine" | "scaling" | "cleanup" | "detail" | "grain" | "color";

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
  { id: "frame", label: "Picture format" },
  { id: "engine", label: "Engine" },
  { id: "scaling", label: "Upscaling" },
  { id: "cleanup", label: "Cleanup" },
  { id: "detail", label: "Detail" },
  { id: "grain", label: "Film grain" },
  { id: "color", label: "Color" },
];

export const ENHANCE_CONTROLS: readonly EnhanceControl[] = [
  {
    type: "select", key: "fit", group: "frame", label: "Framing", targets: BOTH,
    description: "What happens when film and screen have different shapes.",
    options: [{ value: "fit", label: "Fit" }, { value: "fill", label: "Fill" }, { value: "stretch", label: "Stretch" }],
  },
  {
    type: "select", key: "aspect", group: "frame", label: "Aspect ratio", targets: BOTH,
    description: "Corrects films that look squashed or stretched.",
    options: [
      { value: "file", label: "As in the file" },
      ...["4:3", "5:4", "16:9", "1.85:1", "2.39:1"].map((ratio) => ({ value: ratio, label: ratio })),
    ],
  },
  range("zoom", "frame", "Zoom", "Enlarges the picture to push black bars out of view.", [1, 2, 0.01], "×"),
  {
    type: "select", key: "engine", group: "engine", label: "Engine", targets: BOTH,
    description: "Who improves the picture.",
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
    type: "select", key: "targetResolution", group: "scaling", label: "Target resolution", targets: BOTH,
    description: "How finely the picture is calculated.",
    options: [
      { value: "auto", label: "Automatic" },
      { value: "1080p", label: "1080p" },
      { value: "1440p", label: "1440p" },
      { value: "4k", label: "4K" },
    ],
  },
  {
    type: "select", key: "upscaler", group: "scaling", label: "Upscaler", targets: BOTH,
    description: "How missing pixels are filled in.",
    options: [
      { value: "bilinear", label: "Bilinear" },
      { value: "lanczos", label: "Lanczos" },
      { value: "fsr", label: "Edge adaptive" },
      { value: "ai", label: "Edge directed" },
    ],
  },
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
  fit: "fit",
  aspect: "file",
  zoom: 1,
  engine: "native",
  rtxSuperResolution: false,
  rtxHdr: false,
  targetResolution: "auto",
  upscaler: "lanczos",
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

const DEFAULT_FRAME: Readonly<FrameSettings> = {
  fit: DEFAULT_ENHANCE.fit, aspect: DEFAULT_ENHANCE.aspect, zoom: DEFAULT_ENHANCE.zoom,
};

export const isFrameKey = (key: string): key is FrameKey => Object.hasOwn(DEFAULT_FRAME, key);

/** Leaves out the framing. */
export function presetSettings(settings: PresetSettings): PresetSettings {
  return Object.fromEntries(Object.entries(settings).filter(([key]) => !isFrameKey(key))) as unknown as PresetSettings;
}

/** The settings of a preset with the framing that is in use. */
export function withFraming(preset: PresetSettings, { fit, aspect, zoom }: FrameSettings): EnhanceSettings {
  return { ...preset, fit, aspect, zoom };
}

export interface EnhancePreset {
  id: string;
  name: string;
  description: string;
  builtIn: boolean;
  settings: PresetSettings;
}

const preset = (
  id: string, name: string, description: string, settings: Partial<PresetSettings>,
): EnhancePreset => ({
  id, name, description, builtIn: true, settings: presetSettings({ ...DEFAULT_ENHANCE, ...settings }),
});

export const BUILT_IN_PRESETS: readonly EnhancePreset[] = [
  preset("original", "Original", "The file as it is.", {}),
  preset("rtx", "RTX", "Leaves upscaling to the NVIDIA driver.", { rtxSuperResolution: true }),
  preset("balanced", "Balanced", "Light cleanup and sharpening for most films.", {
    engine: "custom", rtxSuperResolution: true, upscaler: "fsr", deblock: 25, deband: 20, sharpen: 30, clarity: 10,
  }),
  preset("sharp", "Sharp", "Supersampled and clearly sharper.", {
    engine: "custom", rtxSuperResolution: true, targetResolution: "4k", upscaler: "fsr", deblock: 25, deband: 20,
    sharpen: 60, sharpenRadius: 1.4, clarity: 25,
  }),
  preset("extreme", "Extreme", "Maximum sharpening with grain on top.", {
    engine: "custom", rtxSuperResolution: true, targetResolution: "4k", upscaler: "ai", deblock: 40, deband: 35,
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

/** Up to 0.2 the size was a factor of the size on screen, named `renderScale`. */
function targetOfRenderScale(scale: number): EnhanceSettings["targetResolution"] {
  if (scale < 1) return "1080p";
  return scale < 1.5 ? "auto" : "4k";
}

/** Turns untrusted input (storage, imported file) into valid settings. */
export function sanitizeEnhance(input: unknown): EnhanceSettings {
  const source = (typeof input === "object" && input !== null ? input : {}) as Record<string, unknown>;
  const result: Record<string, unknown> = { ...DEFAULT_ENHANCE };
  if (typeof source.renderScale === "number") result.targetResolution = targetOfRenderScale(source.renderScale);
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
