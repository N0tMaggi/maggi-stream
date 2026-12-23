/** Jellyfin measures time in ticks of 100 ns. */
const TICKS_PER_SECOND = 10_000_000;

export const ticksToSeconds = (ticks: number): number => ticks / TICKS_PER_SECOND;

export const secondsToTicks = (seconds: number): number =>
  Math.max(0, Math.round(seconds * TICKS_PER_SECOND));
