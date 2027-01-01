/** One question to the server about its time. All four are UTC in milliseconds. */
export interface Measurement {
  sent: number;
  received: number;
  answered: number;
  arrived: number;
}

const KEPT = 8;
/** Clocks drift a little between two measurements. */
const CLOCK_STEP_MS = 5;

const offsetOf = ({ sent, received, answered, arrived }: Measurement): number => (received - sent + (answered - arrived)) / 2;
const delayOf = ({ sent, received, answered, arrived }: Measurement): number => arrived - sent - (answered - received);

/** Finds out how far the clock of the server is ahead, like NTP. The quickest answer is the most exact one. */
export class ClockComparison {
  #measurements: Measurement[] = [];

  add(measurement: Measurement): void {
    // Each one is wrong by half of its delay at most. If two cannot both be right, a clock was set.
    const isPossible = (other: Measurement): boolean =>
      Math.abs(offsetOf(other) - offsetOf(measurement)) <= (delayOf(other) + delayOf(measurement)) / 2 + CLOCK_STEP_MS;
    this.#measurements = [...this.#measurements.filter(isPossible), measurement].slice(-KEPT);
  }

  get #best(): Measurement | undefined {
    return this.#measurements.toSorted((a, b) => delayOf(a) - delayOf(b))[0];
  }

  /** Add this to the own time to get the time of the server. */
  get offsetMs(): number {
    const best = this.#best;
    return best ? offsetOf(best) : 0;
  }

  /** One way to the server. */
  get pingMs(): number {
    const best = this.#best;
    return best ? Math.max(delayOf(best) / 2, 0) : 0;
  }
}
