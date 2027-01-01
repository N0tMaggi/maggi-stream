/** Jellyfin counts positions and times in steps of 100 ns. */
export const TICKS_PER_MS = 10_000;

/** A computer whose clock was set moves by more than this, normal drift stays below. */
const MAX_DRIFT_MS = 50;

/** UTC in milliseconds with a fraction. Can be wrong on purpose. */
export class Clock {
  shiftMs: number;
  #origin = performance.timeOrigin;

  constructor(shiftMs = 0) {
    this.shiftMs = shiftMs;
  }

  now(): number {
    const elapsed = performance.now();
    if (Math.abs(this.#origin + elapsed - Date.now()) > MAX_DRIFT_MS) this.#origin = Date.now() - elapsed;
    return this.#origin + elapsed + this.shiftMs;
  }

  /** For durations, never jumps. */
  monotonic(): number {
    return performance.now();
  }
}

/** Like .NET: 7 decimals, without the zeros at the end unless the milliseconds are 0. */
export function toIso(time: number): string {
  const ticks = Math.round((time - Math.floor(time)) * TICKS_PER_MS);
  const ms = Math.floor(time) + Math.floor(ticks / TICKS_PER_MS);
  const text = new Date(ms).toISOString().slice(0, -1) + String(ticks % TICKS_PER_MS).padStart(4, "0");
  return `${ms % 1000 === 0 ? text : text.replace(/0+$/, "")}Z`;
}

const ISO = /^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(?:\.(\d{1,16}))?(Z|[+-]\d\d:\d\d)?$/;

/** Milliseconds, or `undefined` if Jellyfin would not accept the text. A time without a zone counts as UTC. */
export function parseIso(text: string): number | undefined {
  const [, seconds, decimals = "0", zone = "Z"] = ISO.exec(text) ?? [];
  const time = Date.parse(`${seconds}${zone}`);
  return Number.isNaN(time) ? undefined : time + Number(`0.${decimals}`) * 1000;
}
