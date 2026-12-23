import type { PlaybackProblem, PlayerState } from "@maggi-stream/core";

/** What is known about the current source, independent of the DOM. */
export interface PlaybackFacts {
  readonly loaded: boolean;
  /** The first frame is available. */
  readonly ready: boolean;
  readonly paused: boolean;
  /** Playback waits for data or a seek. */
  readonly stalled: boolean;
  readonly ended: boolean;
  readonly error: PlaybackProblem | null;
}

export type PlaybackEvent =
  | { type: "load" | "unload" | "ready" | "play" | "pause" | "stall" | "flow" | "seek" | "end" }
  | { type: "fail"; problem: PlaybackProblem };

export const IDLE: PlaybackFacts = {
  loaded: false, ready: false, paused: true, stalled: false, ended: false, error: null,
};

export function nextFacts(facts: PlaybackFacts, event: PlaybackEvent): PlaybackFacts {
  if (event.type === "load") return { ...IDLE, loaded: true, paused: false };
  if (event.type === "unload") return IDLE;
  // Nothing revives a failed or missing source except loading another one.
  if (!facts.loaded || facts.error !== null) return facts;
  switch (event.type) {
    case "ready": return { ...facts, ready: true };
    case "play": return { ...facts, paused: false, ended: false };
    case "pause": return { ...facts, paused: true };
    case "stall": return { ...facts, stalled: true };
    case "flow": return { ...facts, ready: true, stalled: false };
    case "seek": return { ...facts, stalled: true, ended: false };
    case "end": return { ...facts, ended: true, stalled: false };
    case "fail": return { ...facts, error: event.problem };
  }
}

export function statusOf(facts: PlaybackFacts): PlayerState["status"] {
  if (!facts.loaded) return "idle";
  if (facts.error !== null) return "error";
  if (!facts.ready) return "loading";
  if (facts.ended) return "ended";
  if (facts.paused) return "paused";
  return facts.stalled ? "buffering" : "playing";
}
