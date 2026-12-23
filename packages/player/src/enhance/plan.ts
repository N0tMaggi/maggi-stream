import type { PresetSettings, Size } from "@maggi-stream/core";
import { sameSize, sizeOf, type Layout } from "./geometry.ts";
import { CLARITY_REDUCTION } from "./params.ts";

export type PassId =
  | "import"
  | "deblock-h" | "deblock-v" | "denoise" | "deband"
  | "bilinear" | "edge-adaptive"
  | "triangle-h" | "triangle-v" | "lanczos-h" | "lanczos-v"
  | "edge-tensor" | "edge-field" | "edge-upscale" | "edge-residual" | "edge-refine" | "edge-crispen"
  | "luma-reduce" | "clarity-blur-h" | "clarity-blur-v" | "clarity"
  | "blockiness" | "sharpen-blur-h" | "sharpen-blur-v" | "sharpen"
  | "present";

export type PassFormat = "rgba16float" | "r16float" | "canvas";

export interface PlanStep {
  pass: PassId;
  /** Indices of earlier steps whose output this step reads. */
  inputs: readonly number[];
  size: Size;
  format: PassFormat;
}

class PlanBuilder {
  readonly steps: PlanStep[] = [];

  add(pass: PassId, inputs: readonly number[], size: Size, format: PassFormat = "rgba16float"): number {
    return this.steps.push({ pass, inputs, size, format }) - 1;
  }

  resample(filter: "triangle" | "lanczos", image: number, to: Size): number {
    const from = this.steps[image]!.size;
    let result = image;
    if (from.width !== to.width) {
      result = this.add(`${filter}-h`, [result], { width: to.width, height: from.height });
    }
    if (from.height !== to.height) result = this.add(`${filter}-v`, [result], to);
    return result;
  }
}

function addCleanup(plan: PlanBuilder, image: number, settings: PresetSettings, size: Size): number {
  let result = image;
  if (settings.deblock > 0) {
    result = plan.add("deblock-h", [result], size);
    result = plan.add("deblock-v", [result], size);
  }
  if (settings.denoise > 0) result = plan.add("denoise", [result], size);
  if (settings.deband > 0) result = plan.add("deband", [result], size);
  return result;
}

function addEdgeDirected(plan: PlanBuilder, image: number, source: Size, target: Size): number {
  const tensor = plan.add("edge-tensor", [image], source);
  const field = plan.add("edge-field", [tensor], source);
  const upscaled = plan.add("edge-upscale", [image, field], target);
  const residual = plan.add("edge-residual", [image, upscaled], source);
  const refined = plan.add("edge-refine", [upscaled, residual, image], target);
  return plan.add("edge-crispen", [refined, field], target);
}

function addScaling(plan: PlanBuilder, image: number, settings: PresetSettings, target: Size): number {
  const source = plan.steps[image]!.size;
  if (sameSize(source, target)) return image;
  const enlarges = target.width >= source.width && target.height >= source.height;
  switch (settings.upscaler) {
    case "bilinear":
      return enlarges ? plan.add("bilinear", [image], target) : plan.resample("triangle", image, target);
    case "fsr":
      if (enlarges) return plan.add("edge-adaptive", [image], target);
      break;
    case "ai":
      if (enlarges) return addEdgeDirected(plan, image, source, target);
      break;
    case "lanczos":
      break;
  }
  return plan.resample("lanczos", image, target);
}

function addClarity(plan: PlanBuilder, image: number, size: Size): number {
  const reduced = {
    width: Math.max(1, Math.ceil(size.width / CLARITY_REDUCTION)),
    height: Math.max(1, Math.ceil(size.height / CLARITY_REDUCTION)),
  };
  const luma = plan.add("luma-reduce", [image], reduced, "r16float");
  const blurH = plan.add("clarity-blur-h", [luma], reduced, "r16float");
  const blurV = plan.add("clarity-blur-v", [blurH], reduced, "r16float");
  return plan.add("clarity", [image, blurV], size);
}

function addSharpen(plan: PlanBuilder, image: number, cleaned: number, source: Size, size: Size): number {
  const mask = plan.add("blockiness", [cleaned], source, "r16float");
  const blurH = plan.add("sharpen-blur-h", [image], size, "r16float");
  const blurV = plan.add("sharpen-blur-v", [blurH], size, "r16float");
  return plan.add("sharpen", [image, blurV, mask], size);
}

/** Lists the passes these settings need, in execution order. */
export function buildPlan(settings: PresetSettings, layout: Layout): PlanStep[] {
  const { render, canvas } = layout;
  const source = sizeOf(layout.source);
  const plan = new PlanBuilder();
  const original = plan.add("import", [], source);
  const cleaned = addCleanup(plan, original, settings, source);
  let image = addScaling(plan, cleaned, settings, render);
  if (settings.clarity > 0) image = addClarity(plan, image, render);
  if (settings.sharpen > 0) image = addSharpen(plan, image, cleaned, source, render);
  image = plan.resample("lanczos", image, sizeOf(layout.image));
  plan.add("present", [image, original], canvas, "canvas");
  return plan.steps;
}

export interface TextureSlot {
  size: Size;
  format: Exclude<PassFormat, "canvas">;
}

export interface TextureAssignment {
  slots: TextureSlot[];
  /** Slot written by each step, `null` for the canvas. */
  outputs: (number | null)[];
}

/** Shares textures between steps whose results are never alive at the same time. */
export function assignTextures(steps: readonly PlanStep[]): TextureAssignment {
  const lastUse = steps.map((_, index) => index);
  steps.forEach((step, index) => step.inputs.forEach((input) => { lastUse[input] = index; }));

  const slots: TextureSlot[] = [];
  const busyUntil: number[] = [];
  const outputs = steps.map(({ size, format }, index) => {
    if (format === "canvas") return null;
    let slot = slots.findIndex((candidate, at) =>
      busyUntil[at]! < index && candidate.format === format && sameSize(candidate.size, size));
    if (slot < 0) slot = slots.push({ size, format }) - 1;
    busyUntil[slot] = lastUse[index]!;
    return slot;
  });
  return { slots, outputs };
}
