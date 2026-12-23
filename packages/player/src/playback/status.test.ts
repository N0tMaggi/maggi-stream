import { describe, expect, it } from "vitest";
import { IDLE, nextFacts, statusOf, type PlaybackEvent } from "./status.ts";

function statusAfter(...events: (Exclude<PlaybackEvent["type"], "fail"> | "fail")[]): string {
  return statusOf(events.reduce((facts, type) =>
    nextFacts(facts, type === "fail" ? { type, problem: "not-decodable" } : { type }), IDLE));
}

describe("playback status", () => {
  it.each([
    [[], "idle"],
    [["load"], "loading"],
    [["load", "play"], "loading"],
    [["load", "ready", "flow"], "playing"],
    [["load", "flow", "stall"], "buffering"],
    [["load", "flow", "seek"], "buffering"],
    [["load", "flow", "seek", "flow"], "playing"],
    [["load", "flow", "pause", "seek"], "paused"],
    [["load", "flow", "end"], "ended"],
    [["load", "flow", "end", "play", "flow"], "playing"],
    [["load", "fail"], "error"],
    [["load", "flow", "unload"], "idle"],
  ] as const)("%j is %s", (events, status) => {
    expect(statusAfter(...events)).toBe(status);
  });

  it("treats rejected autoplay as paused", () => {
    expect(statusAfter("load", "pause", "ready")).toBe("paused");
  });

  it("ignores late events after a failure or without a source", () => {
    expect(statusAfter("load", "fail", "play", "flow")).toBe("error");
    expect(statusAfter("flow", "play", "fail")).toBe("idle");
  });

  it("starts clean with the next source", () => {
    expect(statusAfter("load", "fail", "load")).toBe("loading");
    expect(statusAfter("load", "flow", "end", "load", "ready")).toBe("playing");
  });
});
