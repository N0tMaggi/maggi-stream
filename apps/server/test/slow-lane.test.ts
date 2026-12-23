import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SlowLane } from "../src/session/slow-lane.ts";

beforeEach(() => { vi.useFakeTimers(); });
afterEach(() => { vi.useRealTimers(); });

describe("SlowLane", () => {
  it("admits parallel callers one per interval and refuses the rest", async () => {
    const lane = new SlowLane({ intervalMs: 1_000, maxWaiting: 3 });
    const admitted: number[] = [];
    const calls = [1, 2, 3].map((id) => lane.enter("demo").then(() => admitted.push(id)));
    expect(await lane.enter("demo")).toBe(false);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(admitted).toEqual([1]);
    await vi.advanceTimersByTimeAsync(2_000);
    await Promise.all(calls);
    expect(admitted).toEqual([1, 2, 3]);
  });

  it("keeps names apart and is free again afterwards", async () => {
    const lane = new SlowLane({ intervalMs: 1_000, maxWaiting: 1 });
    const first = lane.enter("a");
    const second = lane.enter("b");
    await vi.advanceTimersByTimeAsync(1_000);
    expect(await Promise.all([first, second])).toEqual([true, true]);
    const again = lane.enter("a");
    await vi.advanceTimersByTimeAsync(1_000);
    expect(await again).toBe(true);
  });
});
