import type { EnhanceSettings } from "@maggi-stream/core";
import type { Layout } from "./geometry.ts";

/** Order defines the uniform buffer layout; the WGSL struct is generated from it. */
export const PARAM_FIELDS = [
  "frameWidth", "frameHeight", "sourceX", "sourceY", "sourceWidth", "sourceHeight",
  "imageX", "imageY", "displayX", "displayY", "displayWidth", "displayHeight",
  "deblock", "denoise", "deband", "antiRinging",
  "sharpen", "sharpenSigma", "clarity", "claritySigma",
  "grain", "grainSize", "grainColor", "grainShadows",
  "brightness", "contrast", "saturation", "inverseGamma", "temperature", "vignette",
  "dither", "split", "frame",
] as const;

export type ParamField = (typeof PARAM_FIELDS)[number];

export const PARAMS_WGSL = `struct Params {\n${PARAM_FIELDS.map((name) => `  ${name}: f32,`).join("\n")}\n}`;

/** Uniform buffers are bound in multiples of 16 bytes. */
export const PARAMS_FLOATS = Math.ceil(PARAM_FIELDS.length / 4) * 4;

/** Clarity works on a picture reduced by this factor. */
export const CLARITY_REDUCTION = 4;
/** Clarity radius relative to the picture height. */
const CLARITY_RADIUS = 0.012;

const OFFSETS = Object.fromEntries(PARAM_FIELDS.map((name, index) => [name, index])) as Record<ParamField, number>;

export interface FrameParams {
  frame: number;
  split: number | null;
}

export function needsColorPass(settings: EnhanceSettings): boolean {
  return settings.brightness !== 0 || settings.contrast !== 0 || settings.saturation !== 0
    || settings.gamma !== 1 || settings.temperature !== 0 || settings.vignette !== 0;
}

/** Writes the values into `target`, which is reused for every frame. */
export function packParams(
  target: Float32Array, settings: EnhanceSettings, layout: Layout, { frame, split }: FrameParams,
): void {
  const { frame: grid, source, image, display, render } = layout;
  const renderRatio = render.height / image.height;
  const values: Record<ParamField, number> = {
    frameWidth: grid.width,
    frameHeight: grid.height,
    sourceX: source.x,
    sourceY: source.y,
    sourceWidth: source.width,
    sourceHeight: source.height,
    imageX: image.x,
    imageY: image.y,
    displayX: display.x,
    displayY: display.y,
    displayWidth: display.width,
    displayHeight: display.height,
    deblock: settings.deblock / 100,
    denoise: settings.denoise / 100,
    deband: settings.deband / 100,
    antiRinging: settings.antiRinging / 100,
    sharpen: settings.sharpen / 100,
    sharpenSigma: settings.sharpenRadius * renderRatio,
    clarity: settings.clarity / 100,
    claritySigma: (render.height * CLARITY_RADIUS) / CLARITY_REDUCTION,
    grain: settings.grain / 100,
    grainSize: settings.grainSize,
    grainColor: settings.grainColor / 100,
    grainShadows: settings.grainShadows / 100,
    brightness: settings.brightness / 100,
    contrast: 1 + settings.contrast / 100,
    saturation: 1 + settings.saturation / 100,
    inverseGamma: 1 / settings.gamma,
    temperature: settings.temperature / 100,
    vignette: settings.vignette / 100,
    dither: settings.deband > 0 || settings.clarity > 0 || needsColorPass(settings) ? 1 : 0,
    split: split ?? -1,
    frame,
  };
  for (const name of PARAM_FIELDS) target[OFFSETS[name]] = values[name];
}
