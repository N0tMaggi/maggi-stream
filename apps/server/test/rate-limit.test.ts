import { describe, expect, it } from "vitest";
import { RateLimiter } from "../src/rate-limit.ts";

describe("RateLimiter", () => {
  it("blocks after the limit until the window ends", () => {
    let now = 0;
    const limiter = new RateLimiter({ limit: 2, windowMs: 10_000, now: () => now });
    expect([limiter.consume("a"), limiter.consume("a"), limiter.consume("a")]).toEqual([0, 0, 10]);
    expect(limiter.consume("b")).toBe(0);
    now = 10_000;
    expect(limiter.consume("a")).toBe(0);
  });

  it("gives refunded attempts back", () => {
    const limiter = new RateLimiter({ limit: 1, windowMs: 1000, now: () => 0 });
    limiter.consume("a");
    limiter.refund("a");
    expect(limiter.consume("a")).toBe(0);
  });

  it("never tracks more keys than allowed", () => {
    const limiter = new RateLimiter({ limit: 1, windowMs: 1000, maxKeys: 5, now: () => 0 });
    for (let index = 0; index < 100; index += 1) limiter.consume(String(index));
    expect(limiter.size).toBe(5);
    expect(limiter.consume("99")).toBe(1);
  });
});
