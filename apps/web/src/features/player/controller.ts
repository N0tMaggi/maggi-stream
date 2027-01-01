import {
  ApiError, type MediaApi, type MediaVersion, type PlaybackProblem, type PlaybackRequest, type PlaybackSource,
  type PlayerBackend, type PlayerState,
} from "@maggi-stream/core";
import type { Together, TogetherRequest, TogetherStatus } from "../../platform/platform.ts";
import { PlaybackReporter } from "./reporter.ts";

export interface PlaybackSnapshot {
  phase: "loading" | "ready" | "failed";
  /** From the server or from the player. */
  error: ApiError | PlaybackProblem | null;
  source: PlaybackSource | null;
  /** True after the original failed and the server converts instead. */
  fallback: boolean;
  player: PlayerState;
  /** Set while this film is the one of a group. Then the group decides what happens to it. */
  group: TogetherStatus | null;
  /** True in a group, also while this film is not the one of the group. */
  inGroup: boolean;
  /** Whether the group played before it began to wait, as it does for a moment with every jump. */
  groupPlays: boolean;
  /** True when the group waits for somebody else for so long that it is worth a message. */
  waiting: boolean;
  /** Where the group is asked to go, until the film is there. */
  seekingTo: number | null;
}

const FALLBACK_BITRATE = 8_000_000;
/** A held key must not make everybody in the group jump many times a second. */
const GROUP_SEEK_MS = 400;
/** After this time the group does not want to go there. */
const GROUP_SEEK_GIVE_UP_MS = 5000;
/** Every jump makes the group wait for a moment. That is not worth a message. */
const WAITING_MS = 800;
/** In seconds. Closer than this, the film has arrived. */
const ARRIVED = 2;

/**
 * The API has no switch for transcoding. A limit below the bitrate of the file
 * makes Jellyfin convert it.
 */
export function transcodingBitrate({ bitrate }: MediaVersion): number {
  return bitrate ? Math.min(FALLBACK_BITRATE, Math.floor(bitrate * 0.8)) : FALLBACK_BITRATE;
}

const followed = (status: TogetherStatus | undefined) => (status?.group && status.following ? status : null);

/** Whether this app is loading itself and shows that. */
export function isBusy({ phase, player: { status } }: PlaybackSnapshot): boolean {
  return phase === "loading" || (phase === "ready" && (status === "loading" || status === "buffering"));
}

/**
 * Whether the button for play shows a pause. In a group, its state counts: the film follows
 * a moment later. To play while the group waits means to start without the others, so the
 * button only offers that together with the message about it.
 */
export function isRunning({ group, groupPlays, waiting, player }: PlaybackSnapshot): boolean {
  // The server knows nothing about the end of the last film.
  if (player.status === "ended") return false;
  if (group) return group.state === "waiting" ? groupPlays && !waiting : group.state === "playing";
  return player.status === "playing" || player.status === "buffering";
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
  readonly #together: Together | null;
  readonly #leaveTogether: (() => void) | undefined;
  #waitingTimer: ReturnType<typeof setTimeout> | undefined;
  #seekPause: ReturnType<typeof setTimeout> | undefined;
  #seekGivesUp: ReturnType<typeof setTimeout> | undefined;
  /** Chosen during the pause after another jump. */
  #nextSeek: number | null = null;

  constructor(api: MediaApi, backend: PlayerBackend, together: Together | null = null) {
    this.#api = api;
    this.backend = backend;
    this.#reporter = new PlaybackReporter(api, () => backend.getState());
    this.#together = together;
    const status = together?.getStatus();
    this.#snapshot = {
      phase: "loading", error: null, source: null, fallback: false, player: backend.getState(),
      group: followed(status), inGroup: Boolean(status?.group), groupPlays: status?.state !== "paused", waiting: false, seekingTo: null,
    };
    this.#leaveTogether = together?.subscribe((event) => {
      if (event.type === "status") this.#onGroupStatus(event.status);
    });
    if (this.#snapshot.inGroup) this.#useNormalRate();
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

  /**
   * Passes a wish on to the group. Returns false outside of a group, where the film is to
   * be moved directly. Everything that affects the others has to come through here.
   */
  ask(request: TogetherRequest): boolean {
    if (!this.#snapshot.group) return false;
    const { type } = request;
    if (type === "play" || type === "pause") this.#update({ groupPlays: type === "play" });
    this.#together?.request(request);
    return true;
  }

  togglePlay(): void {
    const { player, group } = this.#snapshot;
    if (player.status === "ended") {
      this.seek(0);
      // A group that still plays only has to jump.
      if (group && group.state !== "paused") return;
    }
    if (isRunning(this.#snapshot)) this.pause();
    else if (!this.ask({ type: "play" })) void this.backend.play();
  }

  pause(): void {
    if (!this.ask({ type: "pause" })) void this.backend.pause();
  }

  /** For the keys that only play or only pause. */
  setRunning(running: boolean): void {
    const { group, player } = this.#snapshot;
    // While the group waits, the button may mean "start anyway". The key for pause never does.
    const pauses = !running && group?.state === "waiting" && player.status !== "ended";
    if (pauses) this.pause();
    else if (isRunning(this.#snapshot) !== running) this.togglePlay();
  }

  seek(seconds: number): void {
    const { durationSeconds } = this.#snapshot.player;
    const target = Math.min(Math.max(0, seconds), durationSeconds || seconds);
    if (this.#snapshot.group) return this.#seekGroup(target);
    this.#positionSeconds = target;
    void this.backend.seek(target);
    this.#reporter.report(target);
  }

  skip(seconds: number): void {
    this.seek((this.#snapshot.seekingTo ?? this.#snapshot.player.positionSeconds) + seconds);
  }

  destroy(): void {
    this.#attempt += 1;
    this.#endSeek();
    clearTimeout(this.#waitingTimer);
    this.#leaveTogether?.();
    this.#reporter.destroy();
    this.#unsubscribe();
    this.#listeners.clear();
  }

  #onGroupStatus(status: TogetherStatus): void {
    const before = this.#snapshot;
    const group = followed(status);
    const inGroup = status.group !== null;
    if (!group) this.#endSeek();
    let { groupPlays } = before;
    if (status.state !== "waiting") groupPlays = status.state === "playing";
    // A new title starts to play as soon as everybody has it.
    else if (!before.group || before.group.itemId !== status.itemId) groupPlays = true;
    this.#update({ group, inGroup, groupPlays });
    if ((inGroup && !before.inGroup) || (group && !before.group)) this.#useNormalRate();
  }

  /** Everybody in a group watches at the same speed, and nobody can choose another one there. */
  #useNormalRate(): void {
    if (this.backend.getState().rate !== 1) this.backend.setRate(1);
  }

  #seekGroup(target: number): void {
    this.#update({ seekingTo: target });
    clearTimeout(this.#seekGivesUp);
    this.#seekGivesUp = setTimeout(() => this.#endSeek(), GROUP_SEEK_GIVE_UP_MS);
    if (this.#seekPause !== undefined) {
      this.#nextSeek = target;
      return;
    }
    this.ask({ type: "seek", seconds: target });
    this.#seekPause = setTimeout(() => {
      this.#seekPause = undefined;
      const next = this.#nextSeek;
      this.#nextSeek = null;
      if (next !== null) this.#seekGroup(next);
    }, GROUP_SEEK_MS);
  }

  #endSeek(): void {
    clearTimeout(this.#seekPause);
    clearTimeout(this.#seekGivesUp);
    this.#seekPause = undefined;
    this.#nextSeek = null;
    if (this.#snapshot.seekingTo !== null) this.#update({ seekingTo: null });
  }

  async #load(request: PlaybackRequest, fallbackBitrate: number | null): Promise<void> {
    const attempt = ++this.#attempt;
    this.#reporter.stop();
    this.#endSeek();
    this.#request = request;
    this.#fallbackBitrate = fallbackBitrate;
    this.#positionSeconds = request.startSeconds ?? 0;
    this.#update({ phase: "loading", error: null, fallback: fallbackBitrate !== null });
    let source: PlaybackSource;
    try {
      source = await this.#api.playback(fallbackBitrate === null ? request : { ...request, maxBitrate: fallbackBitrate });
    } catch (error) {
      if (attempt === this.#attempt) this.#fail(error instanceof ApiError ? error : new ApiError("unknown", String(error)));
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
    const { seekingTo } = this.#snapshot;
    const arrived = seekingTo !== null && this.#nextSeek === null && Math.abs(player.positionSeconds - seekingTo) < ARRIVED;
    this.#update(arrived ? { player, seekingTo: null } : { player });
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
    this.#fail(reason ?? "unknown");
  }

  #fail(error: ApiError | PlaybackProblem): void {
    this.#update({ phase: "failed", error });
    this.#together?.giveUp();
  }

  #update(change: Partial<PlaybackSnapshot>): void {
    this.#snapshot = { ...this.#snapshot, ...change };
    this.#watchWaiting();
    this.#listeners.forEach((listener) => listener());
  }

  #watchWaiting(): void {
    const { group, waiting } = this.#snapshot;
    if (group?.state === "waiting" && group.connected && !isBusy(this.#snapshot)) {
      if (!waiting) this.#waitingTimer ??= setTimeout(() => this.#update({ waiting: true }), WAITING_MS);
      return;
    }
    clearTimeout(this.#waitingTimer);
    this.#waitingTimer = undefined;
    if (waiting) this.#snapshot = { ...this.#snapshot, waiting: false };
  }
}
