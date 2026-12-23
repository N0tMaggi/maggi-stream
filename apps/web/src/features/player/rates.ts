export const RATES: readonly number[] = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2];

/** The next speed in the given direction, or the same one at either end. */
export function neighbourRate(rate: number, direction: 1 | -1): number {
  const candidates = direction === 1 ? RATES : RATES.toReversed();
  return candidates.find((candidate) => (candidate - rate) * direction > 0) ?? rate;
}
