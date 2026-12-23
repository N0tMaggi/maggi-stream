import { DEFAULT_ENHANCE } from "@maggi-stream/core";
import { describe, expect, it } from "vitest";
import type { Layout } from "./geometry.ts";
import { PARAM_FIELDS, PARAMS_FLOATS, PARAMS_WGSL, packParams, type ParamField } from "./params.ts";

const layout: Layout = {
  canvas: { width: 2560, height: 1440 },
  display: { x: 0, y: 186, width: 2560, height: 1067 },
  frame: { width: 1280, height: 534 },
  source: { x: 0, y: 0, width: 1280, height: 534 },
  image: { x: 0, y: 186, width: 2560, height: 1067 },
  render: { width: 5120, height: 2134 },
};

function pack(change: Partial<typeof DEFAULT_ENHANCE>, split: number | null = null): (field: ParamField) => number {
  const target = new Float32Array(PARAMS_FLOATS);
  packParams(target, { ...DEFAULT_ENHANCE, ...change }, layout, { frame: 7, split });
  return (field) => target[PARAM_FIELDS.indexOf(field)]!;
}

describe("packParams", () => {
  it("uses the field order of the generated WGSL struct", () => {
    const declared = [...PARAMS_WGSL.matchAll(/(\w+): f32,/g)].map(([, name]) => name);
    expect(declared).toEqual([...PARAM_FIELDS]);
    expect(PARAMS_FLOATS % 4).toBe(0);
    expect(PARAMS_FLOATS).toBeGreaterThanOrEqual(PARAM_FIELDS.length);
  });

  it("changes nothing with default settings", () => {
    const value = pack({});
    expect([value("brightness"), value("contrast"), value("saturation"), value("inverseGamma")]).toEqual([0, 1, 1, 1]);
    expect([value("grain"), value("vignette"), value("dither"), value("split")]).toEqual([0, 0, 0, -1]);
  });

  it("scales the sharpen radius with supersampling", () => {
    expect(pack({ sharpenRadius: 1.5 })("sharpenSigma")).toBeCloseTo(3);
  });

  it("passes frame, split and picture position", () => {
    const value = pack({ gamma: 2 }, 0.25);
    expect([value("frame"), value("split"), value("displayY"), value("inverseGamma")]).toEqual([7, 0.25, 186, 0.5]);
  });

  it("dithers when a setting creates new tones", () => {
    expect(pack({ deband: 10 })("dither")).toBe(1);
    expect(pack({ temperature: 5 })("dither")).toBe(1);
  });
});
