import {
  ApiError, type MediaApi, type MediaVersion, type PlaybackProblem, type PlaybackRequest, type PlaybackSource,
  type PlayerBackend, type PlayerState,
} from "@maggi-stream/core";
import { PlaybackReporter } from "./reporter.ts";

export interface PlaybackSnapshot {
  phase: "loading" | "ready" | "failed";
  /** From the server or from the player. */
  error: ApiError | PlaybackProblem | null;
  source: PlaybackSource | null;
  /** True after the original failed and the server converts instead. */
  fallback: boolean;
  player: PlayerState;
}

const FALLBACK_BITRATE = 8_000_000;

/**
 * The API has no switch for transcoding. A limit below the bitrate of the file
 * makes Jellyfin convert it.
 */
export function transcodingBitrate({ bitrate }: MediaVersion): number {
  return bitrate ? Math.min(FALLBACK_BITRATE, Math.floor(bitrate * 0.8)) : FALLBACK_BITRATE;
}

/** Connects one player surface with the server: loading, fallback and reporting. */
export class PlaybackController {
  readonly backend: PlayerBackend;
  readonly #api: MediaApi;
  readonly #reporter: PlaybackReporter;
  readonly #listeners = new Set<() => void>();
  readonly #unsubscribe: () => void;
  #snapshot: PlaybackSnapshot;
  #request: PlaybackRequest | null = null;
  /** Set while the server converts because the original failed. */
  #fallbackBitrate: number | null = null;
  #positionSeconds = 0;
  /** Outdated answers are recognised by their number. */
  #attempt = 0;

  constructor(api: MediaApi, backend: PlayerBackend) {
    this.#api = api;
    this.backend = backend;
    this.#reporter = new PlaybackReporter(api, () => backend.getState());
    this.#snapshot = { phase: "loading", error: null, source: null, fallback: false, player: backend.getState() };
    this.#unsubscribe = backend.subscribe((player) => this.#onPlayerState(player));
  }

  getSnapshot = (): PlaybackSnapshot => this.#snapshot;

  subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  open(request: PlaybackRequest): Promise<void> {
    return this.#load(request, null);
  }

  /** Switches track, version or quality and continues at the same position. */
  async change(change: Partial<PlaybackRequest>): Promise<void> {
    if (!this.#request) return;
    // Another track of a file that needed conversion needs it as well.
    const keepsFile = !("versionId" in change) && !("maxBitrate" in change);
    await this.#load(
      { ...this.#request, ...change, startSeconds: this.#positionSeconds },
      keepsFile ? this.#fallbackBitrate : null,
    );
  }

  /** Starts over with the original file after an error. */
  async retry(): Promise<void> {
    if (this.#request) await this.open({ ...this.#request, startSeconds: this.#positionSeconds });
  }

  /** The limit the viewer chose, `null` for original quality. */
  get maxBitrate(): number | null {
    return this.#request?.maxBitrate ?? null;
  }

  togglePlay(): void {
    const { status } = this.#snapshot.player;
    if (status === "ended") this.seek(0);
    void (status === "playing" || status === "buffering" ? this.backend.pause() : this.backend.play());
  }

  seek(seconds: number): void {
    const { durationSeconds } = this.#snapshot.player;
    const target = Math.min(Math.max(0, seconds), durationSeconds || seconds);
    this.#positionSeconds = target;
    void this.backend.seek(target);
    this.#reporter.report(target);
  }

  skip(seconds: number): void {
    this.seek(this.#snapshot.player.positionSeconds + seconds);
  }

  destroy(): void {
    this.#attempt += 1;
    this.#reporter.destroy();
    this.#unsubscribe();
    this.#listeners.clear();
  }

  async #load(request: PlaybackRequest, fallbackBitrate: number | null): Promise<void> {
    const attempt = ++this.#attempt;
    this.#reporter.stop();
    this.#request = request;
    this.#fallbackBitrate = fallbackBitrate;
    this.#positionSeconds = request.startSeconds ?? 0;
    this.#update({ phase: "loading", error: null, fallback: fallbackBitrate !== null });
    let source: PlaybackSource;
    try {
      source = await this.#api.playback(fallbackBitrate === null ? request : { ...request, maxBitrate: fallbackBitrate });
    } catch (error) {
      if (attempt === this.#attempt) this.#update({ phase: "failed", error: error instanceof ApiError ? error : new ApiError("unknown", String(error)) });
      return;
    }
    if (attempt !== this.#attempt) return;
    this.#reporter.begin(source);
    this.#update({ phase: "ready", source });
    try {
      await this.backend.load(source);
    } catch (error) {
      if (attempt === this.#attempt) this.#onFailure(error instanceof ApiError && error.code !== "unknown" ? error : null);
    }
  }

  #onPlayerState(player: PlayerState): void {
    this.#update({ player });
    // While a new source is requested, the backend still reports on the old one.
    if (this.#snapshot.phase !== "ready") return;
    if (player.status === "error") {
      this.#onFailure(player.error);
      return;
    }
    if (player.status === "playing" || player.status === "paused") this.#positionSeconds = player.positionSeconds;
    this.#reporter.observe(player);
  }

  #onFailure(reason: PlaybackSnapshot["error"]): void {
    const { source, fallback, phase } = this.#snapshot;
    if (phase !== "ready" || !source || !this.#request) return;
    if (!fallback && source.method !== "transcode") {
      void this.#load(
        { ...this.#request, startSeconds: this.#positionSeconds },
        transcodingBitrate(source.version),
      );
      return;
    }
    this.#reporter.stop();
    this.#update({ phase: "failed", error: reason ?? "unknown" });
  }

  #update(change: Partial<PlaybackSnapshot>): void {
    this.#snapshot = { ...this.#snapshot, ...change };
    this.#listeners.forEach((listener) => listener());
  }
}
