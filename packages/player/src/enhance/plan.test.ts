import { BUILT_IN_PRESETS, DEFAULT_ENHANCE, targetScale, type EnhanceSettings, type Size } from "@maggi-stream/core";
import { describe, expect, it } from "vitest";
import { renderSize, type Layout } from "./geometry.ts";
import { PASSES } from "./passes/index.ts";
import { assignTextures, buildPlan } from "./plan.ts";

const HD: Size = { width: 1280, height: 720 };
const QHD: Size = { width: 2560, height: 1440 };

function layoutFor(source: Size, display: Size, scale = 1): Layout {
  const whole = { x: 0, y: 0, ...display };
  return {
    canvas: display, frame: source, source: { x: 0, y: 0, ...source }, display: whole, image: whole,
    render: renderSize(display, scale, { maxDimension: 8192, maxPixels: 5120 * 2880 }),
  };
}

const passes = (change: Partial<EnhanceSettings>, layout = layoutFor(HD, QHD)): string[] =>
  buildPlan({ ...DEFAULT_ENHANCE, ...change }, layout).map((step) => step.pass);

describe("buildPlan", () => {
  it("only copies the frame when nothing has to be done", () => {
    expect(passes({}, layoutFor(HD, HD))).toEqual(["import", "present"]);
  });

  it("cleans the source before scaling and sharpens afterwards", () => {
    expect(passes({ deblock: 1, denoise: 1, deband: 1, upscaler: "fsr", clarity: 1, sharpen: 1 })).toEqual([
      "import", "deblock-h", "deblock-v", "denoise", "deband", "edge-adaptive",
      "luma-reduce", "clarity-blur-h", "clarity-blur-v", "clarity",
      "blockiness", "sharpen-blur-h", "sharpen-blur-v", "sharpen", "present",
    ]);
  });

  it("picks the scaler from the settings", () => {
    expect(passes({ upscaler: "bilinear" })).toContain("bilinear");
    expect(passes({ upscaler: "lanczos" })).toEqual(["import", "lanczos-h", "lanczos-v", "present"]);
    expect(passes({ upscaler: "ai" })).toContain("edge-upscale");
  });

  it("filters properly when the picture gets smaller", () => {
    const smaller = layoutFor(QHD, HD);
    expect(passes({ upscaler: "ai" }, smaller)).toEqual(["import", "lanczos-h", "lanczos-v", "present"]);
    expect(passes({ upscaler: "bilinear" }, smaller)).toEqual(["import", "triangle-h", "triangle-v", "present"]);
  });

  it("scales a supersampled picture down to the display", () => {
    const steps = buildPlan({ ...DEFAULT_ENHANCE, upscaler: "fsr" }, layoutFor(HD, QHD, 2));
    expect(steps.map((step) => step.pass)).toEqual(["import", "edge-adaptive", "lanczos-h", "lanczos-v", "present"]);
    expect(steps[1]?.size).toEqual({ width: 5120, height: 2880 });
    expect(steps[3]?.size).toEqual(QHD);
  });
});

describe.each(BUILT_IN_PRESETS)("preset $id", ({ settings }) => {
  const steps = buildPlan(settings, layoutFor(HD, QHD, targetScale(QHD, settings.targetResolution)));

  it("gives every pass the inputs its shader declares", () => {
    for (const step of steps) {
      expect(step.inputs).toHaveLength(PASSES[step.pass].inputs.length);
      for (const input of step.inputs) expect(input).toBeLessThan(steps.indexOf(step));
    }
  });

  it("never overwrites a texture that is still needed", () => {
    const { slots, outputs } = assignTextures(steps);
    const content = new Map<number, number>();
    steps.forEach((step, index) => {
      const output = outputs[index]!;
      for (const input of step.inputs) {
        const slot = outputs[input]!;
        expect(content.get(slot)).toBe(input);
        expect(slot).not.toBe(output);
      }
      if (output === null) return;
      expect(slots[output]).toEqual({ size: step.size, format: step.format });
      content.set(output, index);
    });
    expect(slots.length).toBeLessThan(steps.length);
  });
});
