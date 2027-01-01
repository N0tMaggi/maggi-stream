import {
  TogetherError, type Together, type TogetherEvent, type TogetherGroup, type TogetherProblem, type TogetherRequest, type TogetherStatus,
} from "../platform/platform.ts";
import { createFakeItems } from "./fakeLibrary.ts";
import type { FakePlayer } from "./fakePlayer.ts";

interface FakeGroup extends TogetherGroup {
  itemId: string | null;
  positionSeconds: number;
}

const OUTSIDE: TogetherStatus = {
  group: null, state: "idle", connected: false, following: false, itemId: null, hasNext: false, hasPrevious: false,
};
const ME = "demo";
const FRIEND = "Anna";

/**
 * Groups without a server. Moves the `FakePlayer` as the app does with the real one, and
 * has a friend who can do everything the others in a group can do.
 */
export class FakeTogether implements Together {
  readonly requests: TogetherRequest[] = [];
  available: FakeGroup[];
  /** Makes every following call fail. */
  failure: TogetherProblem | null = null;
  readonly #delayMs: number;
  readonly #listeners = new Set<(event: TogetherEvent) => void>();
  readonly #episodes = createFakeItems().filter(({ kind }) => kind === "episode");
  #status = OUTSIDE;
  #player: FakePlayer | null = null;

  constructor({ delayMs = 0, available = [] as FakeGroup[] } = {}) {
    this.#delayMs = delayMs;
    this.available = available;
  }

  async groups(): Promise<TogetherGroup[]> {
    await this.#answer();
    return this.available.map(({ id, name, participants }) => ({ id, name, participants }));
  }

  async create(name: string): Promise<void> {
    await this.#answer();
    this.#enter({ id: "own", name, participants: [ME] });
    const source = this.#player?.loaded.at(-1);
    if (source) this.#change({ itemId: source.itemId, following: true, state: this.#player?.getState().status === "paused" ? "paused" : "playing" });
  }

  async join(groupId: string): Promise<void> {
    await this.#answer();
    const group = this.available.find(({ id }) => id === groupId);
    if (!group) throw new TogetherError("group-gone");
    const { id, name, participants, itemId, positionSeconds } = group;
    this.#enter({ id, name, participants: [...participants, ME] });
    if (itemId) this.#open(itemId, positionSeconds);
  }

  leave(): void {
    if (this.#status.group) this.#set(OUTSIDE);
  }

  getStatus = (): TogetherStatus => this.#status;

  request(request: TogetherRequest): void {
    if (!this.#status.group) return;
    this.requests.push(request);
    if (this.#delayMs === 0) this.#apply(request);
    else setTimeout(() => this.#apply(request), this.#delayMs);
  }

  giveUp(): void {
    if (this.#status.group) this.#change({ following: false });
  }

  subscribe(listener: (event: TogetherEvent) => void): () => void {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  }

  /** To be called for every new player. */
  watch(player: FakePlayer): void {
    player.onLoad = ({ itemId }) => {
      this.#player = player;
      if (this.#status.group) this.#change({ itemId, following: true, state: "playing" });
    };
    player.onDestroy = () => {
      if (this.#player !== player) return;
      this.#player = null;
      if (this.#status.group) this.#change({ following: false });
    };
  }

  /** What somebody else does, or what happens to the group. */
  readonly friend = {
    join: (name = FRIEND): void => {
      this.#people((names) => [...names, name]);
      this.emit({ type: "joined", name });
    },
    leave: (name = FRIEND): void => {
      this.#people((names) => names.filter((other) => other !== name));
      this.emit({ type: "left", name });
    },
    does: (request: TogetherRequest): void => this.#apply(request),
    /** Still loads, so the group waits. Goes on with `does({ type: "play" })`. */
    waits: (): void => {
      void this.#player?.pause();
      this.#change({ state: "waiting" });
    },
    stops: (): void => {
      this.#change({ state: "idle", itemId: null, following: false });
      this.emit({ type: "stop" });
    },
  };

  setConnected(connected: boolean): void {
    this.#change({ connected });
  }

  emit(event: TogetherEvent): void {
    this.#listeners.forEach((listener) => listener(event));
  }

  async #answer(): Promise<void> {
    await new Promise((resolve) => setTimeout(resolve, this.#delayMs));
    if (this.failure) throw new TogetherError(this.failure);
  }

  #apply(request: TogetherRequest): void {
    const { itemId, following } = this.#status;
    const player = following ? this.#player : null;
    switch (request.type) {
      case "play":
        void player?.play();
        return this.#change({ state: "playing" });
      case "pause":
        void player?.pause();
        return this.#change({ state: "paused" });
      case "seek":
        void player?.seek(request.seconds);
        // Also after the end of the film.
        if (this.#status.state === "playing") void player?.play();
        return;
      case "open":
        return this.#open(request.itemId, request.startSeconds);
      case "follow":
        return itemId ? this.#open(itemId, 0) : undefined;
      case "next":
      case "previous": {
        const beside = itemId && this.#beside(itemId, request.type === "next" ? 1 : -1);
        return beside ? this.#open(beside, 0) : undefined;
      }
    }
  }

  #open(itemId: string, startSeconds: number): void {
    this.#change({ itemId, following: true, state: "waiting" });
    this.emit({ type: "open", itemId, startSeconds });
  }

  #enter(group: TogetherGroup): void {
    this.#set({ ...OUTSIDE, group, connected: true });
  }

  #people(change: (names: string[]) => string[]): void {
    const { group } = this.#status;
    if (group) this.#change({ group: { ...group, participants: change(group.participants) } });
  }

  #change(change: Partial<TogetherStatus>): void {
    const status = { ...this.#status, ...change };
    const has = (step: 1 | -1) => status.itemId !== null && this.#beside(status.itemId, step) !== null;
    this.#set({ ...status, hasNext: has(1), hasPrevious: has(-1) });
  }

  #set(status: TogetherStatus): void {
    this.#status = status;
    this.emit({ type: "status", status });
  }

  #beside(itemId: string, step: 1 | -1): string | null {
    const index = this.#episodes.findIndex(({ id }) => id === itemId);
    const other = index < 0 ? undefined : this.#episodes[index + step];
    return other && other.seriesId === this.#episodes[index]?.seriesId ? other.id : null;
  }
}

/** For the development server. The friend comes along a little later and can be used in the console as `friend`. */
export function createDevTogether(): FakeTogether {
  const together = new FakeTogether({
    delayMs: 250,
    available: [
      { id: "evening", name: "Film night", participants: ["Anna", "Jonas", "Jonas"], itemId: "series-1-s1-e2", positionSeconds: 600 },
      {
        id: "long", name: "A group with a name that somebody did not want to end and that goes on and on without a break",
        participants: Array.from({ length: 12 }, (_, index) => `Somebody with a long name ${index + 1}`), itemId: null, positionSeconds: 0,
      },
    ],
  });
  let inGroup = false;
  together.subscribe((event) => {
    if (event.type !== "status" || inGroup === (event.status.group !== null)) return;
    inGroup = event.status.group !== null;
    if (event.status.group?.id === "own") setTimeout(() => together.friend.join(), 2500);
  });
  return Object.assign(globalThis, { together, friend: together.friend }).together;
}
