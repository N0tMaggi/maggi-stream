interface Window {
  count: number;
  resetsAt: number;
}

export interface RateLimitOptions {
  limit: number;
  windowMs: number;
  /** Upper bound for tracked keys, which bounds the memory an attacker can claim. */
  maxKeys?: number;
  now?: () => number;
}

/** Fixed window counter per key. */
export class RateLimiter {
  readonly #windows = new Map<string, Window>();
  readonly #limit: number;
  readonly #windowMs: number;
  readonly #maxKeys: number;
  readonly #now: () => number;

  constructor({ limit, windowMs, maxKeys = 10_000, now = Date.now }: RateLimitOptions) {
    this.#limit = limit;
    this.#windowMs = windowMs;
    this.#maxKeys = maxKeys;
    this.#now = now;
  }

  get size(): number {
    return this.#windows.size;
  }

  /** Counts one attempt. Returns the seconds to wait, or 0 if the attempt is allowed. */
  consume(key: string): number {
    const now = this.#now();
    const current = this.#windows.get(key);
    if (current && current.resetsAt > now) {
      if (current.count >= this.#limit) return Math.ceil((current.resetsAt - now) / 1000);
      current.count += 1;
      return 0;
    }
    // Deleting first keeps the map ordered by age, so the first key is always the oldest.
    this.#windows.delete(key);
    this.#prune(now);
    this.#windows.set(key, { count: 1, resetsAt: now + this.#windowMs });
    return 0;
  }

  /** Takes back one attempt, for example after a successful sign-in. */
  refund(key: string): void {
    const current = this.#windows.get(key);
    if (current && current.count > 0) current.count -= 1;
  }

  #prune(now: number): void {
    for (const [key, window] of this.#windows) {
      if (window.resetsAt > now && this.#windows.size < this.#maxKeys) break;
      this.#windows.delete(key);
    }
  }
}
