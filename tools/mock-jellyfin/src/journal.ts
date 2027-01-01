import { toIso } from "./clock.ts";
import type { Clock } from "./clock.ts";

const MAX_ENTRIES = 5000;

interface Who {
  user: string;
  device: string;
}

export type JournalEntry = Who & (
  | { kind: "request"; method: string; path: string; body?: unknown; status: number }
  | { kind: "message"; type: string; data?: unknown; delayMs: number; isDelivered: boolean }
  | { kind: "received"; type: string }
  | { kind: "socket"; event: "open" | "closed" | "lost" }
);

/** What happened around SyncPlay, for tests. Headers and query strings never get in here, they can hold tokens. */
export class Journal {
  readonly #clock: Clock;
  #entries: (JournalEntry & { number: number; at: string })[] = [];
  #count = 0;

  constructor(clock: Clock) {
    this.#clock = clock;
  }

  add(entry: JournalEntry): void {
    this.#entries.push({ number: ++this.#count, at: toIso(this.#clock.now()), ...entry });
    if (this.#entries.length > MAX_ENTRIES) this.#entries.splice(0, this.#entries.length - MAX_ENTRIES);
  }

  after(number: number) {
    return this.#entries.filter((entry) => entry.number > number);
  }

  clear(): void {
    this.#entries = [];
  }
}
