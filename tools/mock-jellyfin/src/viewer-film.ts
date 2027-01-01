/** A film without a picture: only knows where it is. Times are milliseconds of a clock that never jumps. */
export class SimulatedFilm {
  readonly runTimeMs: number;
  readonly #now: () => number;
  #positionMs = 0;
  #startedAt: number | null = null;

  constructor(runTimeMs: number, now: () => number) {
    this.runTimeMs = runTimeMs;
    this.#now = now;
  }

  get isPlaying(): boolean {
    return this.#startedAt !== null;
  }

  get positionMs(): number {
    const elapsed = this.#startedAt === null ? 0 : this.#now() - this.#startedAt;
    return Math.min(this.#positionMs + elapsed, this.runTimeMs);
  }

  play(): void {
    this.#startedAt ??= this.#now();
  }

  pause(): void {
    this.#positionMs = this.positionMs;
    this.#startedAt = null;
  }

  seek(positionMs: number): void {
    this.#positionMs = Math.min(Math.max(positionMs, 0), this.runTimeMs);
    if (this.#startedAt !== null) this.#startedAt = this.#now();
  }
}
