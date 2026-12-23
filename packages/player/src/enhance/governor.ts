const LEVELS = [1, 0.8, 0.65, 0.5, 0.4] as const;
const OVERLOAD = 0.85;
const SUSTAINED_MS = 2000;
const SMOOTHING = 0.1;
/** Longer gaps mean a pause or a hidden tab, not a slow GPU. */
const MAX_GAP_MS = 500;

/**
 * Lowers the internal render scale when frames take too long for a sustained
 * period. It never raises the scale by itself, so the picture cannot oscillate.
 */
export class Governor {
  #level = 0;
  #load: number | null = null;
  #overloadedMs = 0;
  #lastSample: number | null = null;

  get scale(): number {
    return LEVELS[this.#level]!;
  }

  /** Returns true when the scale changed. */
  sample(frameMs: number, budgetMs: number, now: number): boolean {
    const elapsed = this.#lastSample === null ? 0 : now - this.#lastSample;
    this.#lastSample = now;
    if (elapsed > MAX_GAP_MS) this.#overloadedMs = 0;
    const load = Math.min(frameMs / budgetMs, 4);
    this.#load = this.#load === null ? load : this.#load + (load - this.#load) * SMOOTHING;
    if (this.#load <= OVERLOAD) {
      this.#overloadedMs = 0;
      return false;
    }
    if (elapsed <= MAX_GAP_MS) this.#overloadedMs += elapsed;
    if (this.#overloadedMs < SUSTAINED_MS || this.#level === LEVELS.length - 1) return false;
    this.#level += 1;
    this.#load = null;
    this.#overloadedMs = 0;
    return true;
  }

  reset(): void {
    this.#level = 0;
    this.#load = null;
    this.#overloadedMs = 0;
    this.#lastSample = null;
  }
}
