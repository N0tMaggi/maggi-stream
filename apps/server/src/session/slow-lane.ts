const delay = (ms: number): Promise<void> => new Promise((resolve) => { setTimeout(resolve, ms); });

export interface SlowLaneOptions {
  /** Pause before every admission, which bounds the throughput per key. */
  intervalMs: number;
  maxWaiting: number;
}

/** Admits callers with the same key one after another instead of refusing them right away. */
export class SlowLane {
  readonly #lanes = new Map<string, { waiting: number; tail: Promise<void> }>();
  readonly #intervalMs: number;
  readonly #maxWaiting: number;

  constructor({ intervalMs, maxWaiting }: SlowLaneOptions) {
    this.#intervalMs = intervalMs;
    this.#maxWaiting = maxWaiting;
  }

  /** Resolves to `false` at once if too many callers are already waiting. */
  async enter(key: string): Promise<boolean> {
    const lane = this.#lanes.get(key) ?? { waiting: 0, tail: Promise.resolve() };
    if (lane.waiting >= this.#maxWaiting) return false;
    lane.waiting += 1;
    lane.tail = lane.tail.then(() => delay(this.#intervalMs));
    this.#lanes.set(key, lane);
    await lane.tail;
    lane.waiting -= 1;
    if (lane.waiting === 0) this.#lanes.delete(key);
    return true;
  }
}
