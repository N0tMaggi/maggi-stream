import {
  DEFAULT_ENHANCE, ENHANCE_CONTROLS, type EnhanceSettings, type PlayerCapabilities, type RangeControl,
} from "@maggi-stream/core";
import { describe, expect, it } from "vitest";
import { WEB_CAPABILITIES } from "../../dev/fakePlayer.ts";
import { compareReason, disabledReason, rangeStops, snap, visibleGroups } from "./controls.ts";

const CUSTOM = { ...DEFAULT_ENHANCE, engine: "custom" as const };
const keys = (target: "webgpu" | "mpv") =>
  visibleGroups({ ...WEB_CAPABILITIES, target }).flatMap((group) => group.controls.map((control) => control.key));
const range = (key: string) => ENHANCE_CONTROLS.find((control) => control.key === key) as RangeControl;

describe("availability", () => {
  it("shows RTX controls only on the desktop", () => {
    expect(keys("webgpu")).not.toContain("rtxHdr");
    expect(keys("mpv")).toContain("rtxHdr");
  });

  it("explains controls without effect", () => {
    expect(disabledReason("sharpen", DEFAULT_ENHANCE, WEB_CAPABILITIES)).toBe("needs-custom");
    expect(disabledReason("sharpen", CUSTOM, WEB_CAPABILITIES)).toBeNull();
    expect(disabledReason("grainSize", CUSTOM, WEB_CAPABILITIES)).toBe("needs-grain");
    expect(compareReason(WEB_CAPABILITIES)).toBeNull();
    expect(compareReason({ ...WEB_CAPABILITIES, compare: false })).toBe("no-compare");
  });

  it("offers the target resolution wherever something is calculated", () => {
    const rtx = { ...WEB_CAPABILITIES, target: "mpv" as const, rtxSuperResolution: true };
    const reason = (settings: Partial<EnhanceSettings>, capabilities: PlayerCapabilities) =>
      disabledReason("targetResolution", { ...DEFAULT_ENHANCE, ...settings }, capabilities);
    expect(reason({ engine: "custom" }, WEB_CAPABILITIES)).toBeNull();
    expect(reason({ rtxSuperResolution: true }, WEB_CAPABILITIES)).toBe("needs-custom");
    expect(reason({ rtxSuperResolution: true }, rtx)).toBeNull();
    expect(reason({ engine: "custom" }, rtx)).toBeNull();
    expect(reason({}, rtx)).toBe("needs-custom-or-rtx");
  });

  it("keeps the picture format available with every engine", () => {
    const capabilities = { ...WEB_CAPABILITIES, customPipeline: false, customPipelineReason: "no-webgpu" as const };
    for (const settings of [DEFAULT_ENHANCE, CUSTOM]) {
      for (const key of ["fit", "aspect", "zoom"] as const) expect(disabledReason(key, settings, capabilities)).toBeNull();
    }
    expect(disabledReason("aspect", { ...CUSTOM, fit: "stretch" }, WEB_CAPABILITIES)).toBe("stretched");
  });

  it("passes on why the pipeline cannot run", () => {
    const capabilities = { ...WEB_CAPABILITIES, customPipeline: false, customPipelineReason: "no-webgpu" as const };
    expect(disabledReason("engine", DEFAULT_ENHANCE, capabilities)).toBe("no-webgpu");
    expect(disabledReason("sharpen", CUSTOM, capabilities)).toBe("no-webgpu");
  });
});

describe("range values", () => {
  it("snaps to the step without rounding noise", () => {
    expect(snap(range("grainSize"), 1.23)).toBe(1.2);
    expect(snap(range("gamma"), 99)).toBe(2);
  });

  it("offers the current value between the stops", () => {
    expect(rangeStops(range("sharpen"), 30)).toEqual([0, 25, 30, 50, 75, 100]);
  });
});
