import { describe, expect, it } from "vitest";
import { Governor } from "./governor.ts";

const BUDGET = 40;

function run(governor: Governor, frameMs: number, seconds: number, from = 0): number {
  let changes = 0;
  for (let now = from; now < from + seconds * 1000; now += BUDGET) {
    if (governor.sample(frameMs, BUDGET, now)) changes += 1;
  }
  return changes;
}

describe("Governor", () => {
  it("stays at full scale while frames are in time", () => {
    const governor = new Governor();
    expect(run(governor, 20, 30)).toBe(0);
    expect(governor.scale).toBe(1);
  });

  it("ignores a short spike", () => {
    const governor = new Governor();
    run(governor, 10, 5);
    run(governor, 80, 1, 5000);
    run(governor, 10, 5, 6000);
    expect(governor.scale).toBe(1);
  });

  it("goes down one step at a time and stops at the lowest", () => {
    const governor = new Governor();
    expect(run(governor, 80, 2.5)).toBe(1);
    expect(governor.scale).toBe(0.8);
    run(governor, 80, 60, 2500);
    expect(governor.scale).toBe(0.4);
  });

  it("does not count time during which nothing was drawn", () => {
    const governor = new Governor();
    run(governor, 80, 1);
    expect(governor.sample(80, BUDGET, 60_000)).toBe(false);
    expect(governor.scale).toBe(1);
  });

  it("returns to full scale on reset", () => {
    const governor = new Governor();
    run(governor, 80, 5);
    governor.reset();
    expect(governor.scale).toBe(1);
  });
});
