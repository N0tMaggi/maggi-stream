/**
 * Sends values one after the other and skips those that are outdated by the
 * time the previous one has arrived. Keeps sliders smooth and in order.
 */
export class LatestSender<T> {
  readonly #send: (value: T) => Promise<unknown>;
  #next: { value: T } | null = null;
  #busy = false;

  constructor(send: (value: T) => Promise<unknown>) {
    this.#send = send;
  }

  push(value: T): void {
    this.#next = { value };
    if (!this.#busy) void this.#drain();
  }

  async #drain(): Promise<void> {
    this.#busy = true;
    while (this.#next) {
      const { value } = this.#next;
      this.#next = null;
      // A closed player rejects everything. There is nothing left to change then.
      await this.#send(value).catch(() => undefined);
    }
    this.#busy = false;
  }
}
