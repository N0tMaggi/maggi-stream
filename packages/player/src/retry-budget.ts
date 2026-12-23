/** Allows a limited number of attempts within a sliding time window. */
export class RetryBudget {
  readonly #max: number;
  readonly #windowMs: number;
  #attempts: number[] = [];

  constructor(max: number, windowMs: number) {
    this.#max = max;
    this.#windowMs = windowMs;
  }

  /** Returns the attempt number starting at 1, or `null` when none is left. */
  take(now = performance.now()): number | null {
    this.#attempts = this.#attempts.filter((time) => now - time < this.#windowMs);
    if (this.#attempts.length >= this.#max) return null;
    return this.#attempts.push(now);
  }
}
