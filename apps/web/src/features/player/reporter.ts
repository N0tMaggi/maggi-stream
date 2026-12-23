import type { MediaApi, PlaybackProgress, PlaybackSource, PlayerState } from "@maggi-stream/core";

export const REPORT_INTERVAL_MS = 10_000;

type ReportApi = Pick<MediaApi, "reportStart" | "reportProgress" | "reportStopped">;

/** Tells the server what is being watched, so that it can be resumed anywhere. */
export class PlaybackReporter {
  readonly #api: ReportApi;
  readonly #getState: () => PlayerState;
  #source: PlaybackSource | null = null;
  #started = false;
  #paused = false;
  #positionSeconds = 0;
  #timer: ReturnType<typeof setInterval> | undefined;

  constructor(api: ReportApi, getState: () => PlayerState) {
    this.#api = api;
    this.#getState = getState;
    window.addEventListener("pagehide", this.#onPageHide);
    window.addEventListener("pageshow", this.#onPageShow);
  }

  begin(source: PlaybackSource): void {
    this.stop();
    this.#source = source;
    this.#positionSeconds = source.startSeconds;
  }

  observe(state: PlayerState): void {
    if (!this.#source) return;
    if (state.status === "ended") {
      this.#positionSeconds = state.durationSeconds;
      this.stop();
      return;
    }
    // Loading and failed states can carry a position of 0 that must not be stored.
    if (state.status !== "playing" && state.status !== "paused") return;
    this.#positionSeconds = state.positionSeconds;
    const paused = state.status === "paused";
    if (!this.#started) {
      this.#started = true;
      this.#paused = paused;
      this.#send(this.#api.reportStart(this.#progress(this.#source)));
      this.#timer = setInterval(() => this.report(), REPORT_INTERVAL_MS);
    } else if (paused !== this.#paused) {
      this.#paused = paused;
      this.report();
    }
  }

  /** Sends the position right now, for example after seeking. */
  report(positionSeconds = this.#positionSeconds): void {
    if (!this.#source || !this.#started) return;
    this.#positionSeconds = positionSeconds;
    this.#send(this.#api.reportProgress(this.#progress(this.#source)));
  }

  stop(): void {
    clearInterval(this.#timer);
    if (this.#source && this.#started) this.#send(this.#api.reportStopped(this.#progress(this.#source)));
    this.#source = null;
    this.#started = false;
  }

  destroy(): void {
    this.stop();
    window.removeEventListener("pagehide", this.#onPageHide);
    window.removeEventListener("pageshow", this.#onPageShow);
  }

  readonly #onPageHide = () => {
    const source = this.#source;
    this.stop();
    // The page may come back from the back/forward cache.
    this.#source = source;
  };

  readonly #onPageShow = (event: PageTransitionEvent) => {
    if (event.persisted) this.observe(this.#getState());
  };

  #progress(source: PlaybackSource): PlaybackProgress {
    const { muted, volume } = this.#getState();
    return { source, positionSeconds: this.#positionSeconds, paused: this.#paused, muted, volume };
  }

  /** A lost report is replaced by the next one. An ended session is handled by `watchSession`. */
  #send(request: Promise<void>): void {
    request.catch(() => undefined);
  }
}
