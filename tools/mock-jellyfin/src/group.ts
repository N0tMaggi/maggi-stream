import { TICKS_PER_MS, toIso } from "./clock.ts";
import type { Clock } from "./clock.ts";
import { newId, NO_ID, PlayQueue } from "./play-queue.ts";
import type { RepeatMode, ShuffleMode } from "./play-queue.ts";
import type { Rules } from "./sync-play-versions.ts";

const DEFAULT_PING_MS = 500;
const MAX_PING_MS = 10_000;
/** How far off a member may be and still count as ready. */
const TOLERANCE_TICKS = 500 * TICKS_PER_MS;
/** The same for one that is playing and only has to catch up. */
const CATCH_UP_TICKS = 60_000 * TICKS_PER_MS;
/** A report that seems older or newer than this comes from a wrong clock. */
const MAX_CLOCK_ERROR_MS = 2000;

export interface Member {
  sessionId: string;
  userId: string;
  userName: string;
}

interface MemberState extends Member {
  pingMs: number;
  isBuffering: boolean;
  ignoresWait: boolean;
}

export interface Report {
  /** UTC in milliseconds. */
  when: number;
  positionTicks: number;
  isPlaying: boolean;
  playlistItemId: string;
}

export type GroupRequest =
  | { action: "Play"; itemIds: string[]; index: number; positionTicks: number }
  | { action: "SetPlaylistItem" | "NextItem" | "PreviousItem"; playlistItemId: string }
  | { action: "RemoveFromPlaylist"; playlistItemIds: string[]; clearsAll: boolean; clearsPlaying: boolean }
  | { action: "MovePlaylistItem"; playlistItemId: string; index: number }
  | { action: "Queue"; itemIds: string[]; isNext: boolean }
  | { action: "Unpause" | "Pause" | "Stop" }
  | { action: "Seek"; positionTicks: number }
  | ({ action: "Buffer" | "Ready" } & Report)
  | { action: "SetRepeatMode"; mode: RepeatMode }
  | { action: "SetShuffleMode"; mode: ShuffleMode }
  | { action: "Ping"; pingMs: number }
  | { action: "IgnoreWait"; ignoresWait: boolean };

type StateName = "Idle" | "Waiting" | "Paused" | "Playing";

/** What is only known while the group waits for somebody. */
interface Waiting {
  name: "Waiting";
  /** Play when everybody is ready. */
  resumes: boolean;
  /** The position or the title has changed, so nobody can just catch up. */
  hasJumped: boolean;
  cameFrom: StateName;
}

type State = { name: "Idle" } | { name: "Paused" } | { name: "Playing"; ignoresBuffering: boolean } | Waiting;

type QueueReason =
  | "NewPlaylist" | "SetCurrentItem" | "RemoveItems" | "MoveItem" | "Queue" | "QueueNext" | "NextItem" | "PreviousItem" | "RepeatMode" | "ShuffleMode";
type CommandName = "Unpause" | "Pause" | "Stop" | "Seek";
type Recipients = "all" | "self" | "others" | "ready";

/** What a group has to know about the server around it. */
export interface GroupContext {
  clock: Clock;
  rules: () => Rules;
  /** How long to wait for a member, 0 for ever. */
  waitMs: () => number;
  runTimeTicks: (itemId: string) => number;
  canSee: (userId: string, itemId: string) => boolean;
  send: (sessionId: string, type: "SyncPlayCommand" | "SyncPlayGroupUpdate", data: unknown) => void;
}

/** A group of Jellyfin's SyncPlay. It decides where the film is and who has to wait for whom. */
export class Group {
  readonly id = newId();
  readonly name: string;
  readonly #context: GroupContext;
  readonly #members = new Map<string, MemberState>();
  readonly #queue = new PlayQueue();
  #state: State = { name: "Idle" };
  #runTimeTicks = 0;
  /** The film is here at `#since`, and moves from then on while playing. */
  #positionTicks = 0;
  #since: number;
  #deadline: number | null = null;

  constructor(name: string, context: GroupContext) {
    this.name = name;
    this.#context = context;
    this.#since = context.clock.now();
    this.#queue.changedAt = this.#since;
  }

  get isEmpty(): boolean {
    return this.#members.size === 0;
  }

  info() {
    return {
      GroupId: this.id, GroupName: this.name, State: this.#state.name,
      // As in Jellyfin: a user with two devices is there once.
      Participants: [...new Set([...this.#members.values()].map(({ userName }) => userName))],
      LastUpdatedAt: toIso(this.#context.clock.now()),
    };
  }

  /** Everything, for somebody who looks for a mistake. */
  details() {
    return {
      ...this.info(), State: this.#state, PositionTicks: this.#positionTicks, Since: toIso(this.#since),
      PlayingItemIndex: this.#queue.playingIndex, Playlist: this.#queue.entries, Members: [...this.#members.values()],
    };
  }

  canBeSeenBy(userId: string): boolean {
    return this.#queue.entries.every(({ ItemId }) => this.#context.canSee(userId, ItemId));
  }

  /** Starts with what the first member is playing already, if the server knows about it. */
  create(member: Member, playing: { itemId: string; queue: string[]; positionTicks: number; isPaused: boolean } | null): void {
    this.#add(member);
    if (playing) {
      this.#queue.replace(playing.queue, playing.queue.indexOf(playing.itemId));
      this.#queue.changedAt = this.#context.clock.now();
      this.#runTimeTicks = this.#context.runTimeTicks(playing.itemId);
      this.#positionTicks = playing.positionTicks;
      this.#state = { name: "Waiting", resumes: !playing.isPaused, hasJumped: false, cameFrom: "Waiting" };
    }
    this.#update(member.sessionId, "self", "GroupJoined", this.info());
    this.#welcome(member.sessionId);
  }

  /** Also for somebody who is in the group already and lost track. */
  join(member: Member): void {
    this.#add(member);
    this.#update(member.sessionId, "self", "GroupJoined", this.info());
    this.#update(member.sessionId, "others", "UserJoined", member.userName);
    this.#welcome(member.sessionId);
  }

  leave({ sessionId, userName }: Member): void {
    if (this.#state.name === "Waiting") {
      this.#setBuffering(sessionId, false);
      this.#goOnIfReady(sessionId);
    }
    this.#members.delete(sessionId);
    this.#watchDeadline();
    // With dashes, unlike all other ids.
    this.#update(sessionId, "self", "GroupLeft", this.id.replace(/^(.{8})(.{4})(.{4})(.{4})/, "$1-$2-$3-$4-"));
    this.#update(sessionId, "others", "UserLeft", userName);
  }

  handle(sessionId: string, request: GroupRequest): void {
    switch (request.action) {
      case "Play":
        return this.#change(sessionId, "NewPlaylist", () => this.#replaceQueue(request.itemIds, request.index, request.positionTicks));
      case "SetPlaylistItem":
        return this.#change(sessionId, "SetCurrentItem", () => {
          const isFound = this.#queue.select(request.playlistItemId);
          this.#restart();
          return isFound;
        });
      case "NextItem":
      case "PreviousItem":
        return this.#step(sessionId, request.action, request.playlistItemId);
      case "RemoveFromPlaylist":
        return this.#remove(sessionId, request);
      case "MovePlaylistItem":
        if (this.#queue.move(request.playlistItemId, request.index)) this.#queueChanged(sessionId, "MoveItem");
        return;
      case "Queue":
        if (request.itemIds.length === 0 || !this.#canAllSee(request.itemIds)) return;
        this.#queue.add(request.itemIds, request.isNext);
        return this.#queueChanged(sessionId, request.isNext ? "QueueNext" : "Queue");
      case "SetRepeatMode":
        this.#queue.repeat = request.mode;
        return this.#queueChanged(sessionId, "RepeatMode");
      case "SetShuffleMode":
        this.#queue.setShuffle(request.mode);
        return this.#queueChanged(sessionId, "ShuffleMode");
      case "Unpause":
        return this.#unpause(sessionId);
      case "Pause":
        return this.#pause(sessionId);
      case "Stop":
        return this.#stop(sessionId);
      case "Seek":
        return this.#seek(sessionId, request.positionTicks);
      case "Buffer":
        return this.#buffer(sessionId, request);
      case "Ready":
        return this.#ready(sessionId, request);
      case "Ping": {
        const member = this.#members.get(sessionId);
        if (member) member.pingMs = this.#context.rules().limitsPing ? Math.min(Math.max(request.pingMs, 0), MAX_PING_MS) : request.pingMs;
        return;
      }
      case "IgnoreWait": {
        const member = this.#members.get(sessionId);
        if (member) member.ignoresWait = request.ignoresWait;
        this.#watchDeadline();
        if (this.#state.name === "Waiting") this.#goOnIfReady(sessionId);
      }
    }
  }

  /** Call it every now and then: gives up on members that took too long. */
  checkDeadline(): void {
    if (this.#deadline === null || this.#deadline > this.#context.clock.monotonic()) return;
    this.#deadline = null;
    const late = [...this.#members.values()].find((member) => member.isBuffering && !member.ignoresWait);
    if (this.#state.name !== "Waiting" || !late) return;
    if (this.#state.resumes) return this.#unpause(late.sessionId);
    this.#setAllBuffering(false);
    this.#enter({ name: "Paused" });
    this.#command(late.sessionId, "all", "Pause");
    this.#stateChanged(late.sessionId, "Pause");
  }

  // Members

  #add({ sessionId, userId, userName }: Member): void {
    if (this.#members.has(sessionId)) return;
    this.#members.set(sessionId, { sessionId, userId, userName, pingMs: DEFAULT_PING_MS, isBuffering: false, ignoresWait: false });
  }

  /** Tells a new member where the group is. Everybody waits until it is there, too. */
  #welcome(sessionId: string): void {
    if (this.#state.name === "Idle") return this.#command(sessionId, "self", "Stop");
    const wasPlaying = this.#state.name === "Playing";
    const waiting = this.#wait();
    if (wasPlaying) {
      waiting.resumes = true;
      this.#settle();
    }
    this.#sendQueue(sessionId, "self", "NewPlaylist");
    this.#setBuffering(sessionId, true);
    this.#command(sessionId, "ready", "Pause");
  }

  get #isWaitingForSomebody(): boolean {
    return [...this.#members.values()].some((member) => member.isBuffering && !member.ignoresWait);
  }

  get #highestPingMs(): number {
    return this.isEmpty ? DEFAULT_PING_MS : Math.max(...[...this.#members.values()].map(({ pingMs }) => pingMs));
  }

  #setBuffering(sessionId: string, isBuffering: boolean): void {
    const member = this.#members.get(sessionId);
    if (member) member.isBuffering = isBuffering;
    this.#watchDeadline();
  }

  #setAllBuffering(isBuffering: boolean): void {
    for (const member of this.#members.values()) member.isBuffering = isBuffering;
    if (isBuffering) this.#deadline = null;
    this.#watchDeadline();
  }

  /** The time runs for the whole wait. Reports of somebody who is still loading do not extend it. */
  #watchDeadline(): void {
    const waitMs = this.#context.waitMs();
    if (this.#state.name !== "Waiting" || !this.#isWaitingForSomebody || waitMs === 0) this.#deadline = null;
    else this.#deadline ??= this.#context.clock.monotonic() + waitMs;
  }

  #canAllSee(itemIds: readonly string[]): boolean {
    return [...this.#members.values()].every(({ userId }) => itemIds.every((itemId) => this.#context.canSee(userId, itemId)));
  }

  // States

  #enter(state: State): void {
    this.#state = state;
    if (state.name !== "Waiting") this.#deadline = null;
  }

  /** The wait that is going on, or a new one. */
  #wait(): Waiting {
    if (this.#state.name === "Waiting") return this.#state;
    const waiting: Waiting = { name: "Waiting", resumes: false, hasJumped: false, cameFrom: this.#state.name };
    this.#enter(waiting);
    return waiting;
  }

  /** Brings the position up to now. Nothing has moved yet if the start is still ahead. */
  #settle(): void {
    const now = this.#context.clock.now();
    this.#positionTicks += this.#elapsedTicks(now);
    this.#since = now;
  }

  #elapsedTicks(now: number): number {
    return Math.max(Math.round((now - this.#since) * TICKS_PER_MS), 0);
  }

  #restart(): void {
    this.#runTimeTicks = this.#queue.playing ? this.#context.runTimeTicks(this.#queue.playing.ItemId) : 0;
    this.#positionTicks = 0;
    this.#since = this.#context.clock.now();
  }

  /** Starts a little later, so that the command reaches everybody in time. */
  #start(sessionId: string, ignoresBuffering = false): void {
    this.#enter({ name: "Playing", ignoresBuffering });
    this.#since = this.#context.clock.now() + Math.max(this.#highestPingMs * 2, DEFAULT_PING_MS);
    this.#command(sessionId, "all", "Unpause");
    this.#stateChanged(sessionId, "Unpause");
  }

  #goOnIfReady(sessionId: string): void {
    if (this.#state.name !== "Waiting" || this.#isWaitingForSomebody) return;
    if (this.#state.resumes) this.#start(sessionId);
    // Nobody is told about this one.
    else this.#enter({ name: "Paused" });
  }

  #unpause(sessionId: string): void {
    switch (this.#state.name) {
      case "Idle": {
        const waiting = this.#wait();
        waiting.resumes = true;
        waiting.hasJumped = true;
        this.#positionTicks = 0;
        this.#since = this.#context.clock.now();
        this.#sendQueue(sessionId, "all", "NewPlaylist");
        return this.#setAllBuffering(true);
      }
      case "Waiting":
        if (this.#state.resumes) {
          // Somebody does not want to wait any longer. Who is late has to catch up.
          this.#setAllBuffering(false);
          return this.#start(sessionId, true);
        }
        this.#state.resumes = true;
        return this.#stateChanged(sessionId, "Unpause");
      case "Paused":
        return this.#start(sessionId);
      case "Playing":
        return this.#command(sessionId, "self", "Unpause");
    }
  }

  #pause(sessionId: string): void {
    switch (this.#state.name) {
      case "Idle":
        return this.#command(sessionId, "self", "Stop");
      case "Waiting":
        this.#state.resumes = false;
        return this.#stateChanged(sessionId, "Pause");
      case "Paused":
        return this.#command(sessionId, "self", "Pause");
      case "Playing":
        return this.#pauseAll(sessionId);
    }
  }

  #pauseAll(sessionId: string): void {
    this.#enter({ name: "Paused" });
    this.#settle();
    this.#command(sessionId, "all", "Pause");
    this.#stateChanged(sessionId, "Pause");
  }

  #stop(sessionId: string): void {
    const recipients = this.#state.name === "Idle" ? "self" : "all";
    this.#enter({ name: "Idle" });
    this.#command(sessionId, recipients, "Stop");
  }

  #seek(sessionId: string, positionTicks: number): void {
    if (this.#state.name === "Idle") return this.#command(sessionId, "self", "Stop");
    const { name } = this.#state;
    const waiting = this.#wait();
    if (name !== "Waiting") waiting.resumes = name === "Playing";
    waiting.hasJumped = true;
    this.#positionTicks = this.#withinFilm(positionTicks);
    this.#since = this.#context.clock.now();
    this.#command(sessionId, "all", "Seek");
    this.#setAllBuffering(true);
    this.#stateChanged(sessionId, "Seek");
  }

  #withinFilm(ticks: number): number {
    return Math.min(Math.max(ticks, 0), this.#runTimeTicks);
  }

  // Reports of members

  /** A member with another title gets the right one again. */
  #hasWrongTitle(sessionId: string, { playlistItemId }: Report): boolean {
    if (playlistItemId === (this.#queue.playing?.PlaylistItemId ?? NO_ID)) return false;
    this.#sendQueue(sessionId, "self", "SetCurrentItem");
    this.#setBuffering(sessionId, true);
    return true;
  }

  #buffer(sessionId: string, report: Report): void {
    const before = this.#state;
    if (before.name === "Idle") return this.#command(sessionId, "self", "Stop");
    if (before.name === "Playing" && before.ignoresBuffering) return;
    const waiting = this.#wait();
    if (this.#hasWrongTitle(sessionId, report)) return;
    if (before.name !== "Waiting") waiting.resumes = before.name === "Playing";
    this.#setBuffering(sessionId, true);
    if (before.name === "Playing") {
      this.#settle();
      this.#command(sessionId, "ready", "Pause");
    } else if (!waiting.resumes) {
      this.#command(sessionId, "self", "Pause");
    }
    this.#stateChanged(sessionId, "Buffer");
  }

  #ready(sessionId: string, report: Report): void {
    switch (this.#state.name) {
      case "Idle":
        return this.#command(sessionId, "self", "Stop");
      case "Paused":
        return this.#command(sessionId, "self", "Pause");
      case "Playing":
        return this.#command(sessionId, "self", "Unpause");
      case "Waiting":
        if (this.#hasWrongTitle(sessionId, report)) return;
        return this.#state.resumes ? this.#readyToPlay(sessionId, report, this.#state) : this.#readyToPause(sessionId, report, this.#state);
    }
  }

  #readyToPlay(sessionId: string, report: Report, { hasJumped }: Waiting): void {
    const rules = this.#context.rules();
    const now = this.#context.clock.now();
    // A film that runs has moved on since the report was sent.
    const age = now - report.when;
    const moved = report.isPlaying && Math.abs(age) <= MAX_CLOCK_ERROR_MS ? Math.round(age * TICKS_PER_MS) : 0;
    const behind = this.#positionTicks - (this.#withinFilm(report.positionTicks) + moved);

    const catchesUp = report.isPlaying && !hasJumped;
    const limit = !report.isPlaying || rules.correctsPlaying ? (catchesUp ? CATCH_UP_TICKS : TOLERANCE_TICKS) : Infinity;
    if (Math.abs(behind) > limit) return this.#correct(sessionId);

    this.#setBuffering(sessionId, false);
    if (this.#isWaitingForSomebody) return this.#command(sessionId, "self", "Pause", now + behind / TICKS_PER_MS);

    const leadTicks = this.#highestPingMs * 2 * TICKS_PER_MS;
    if (behind > leadTicks) {
      // It plays already. The others start when it reaches them.
      this.#since = now + behind / TICKS_PER_MS;
      this.#command(sessionId, report.isPlaying ? "others" : "all", "Unpause");
    } else {
      // Older versions took the default ping for ticks here, so it had no effect.
      this.#since = now + Math.max(leadTicks, rules.limitsPing ? DEFAULT_PING_MS * TICKS_PER_MS : DEFAULT_PING_MS) / TICKS_PER_MS;
      this.#command(sessionId, "all", "Unpause");
    }
    this.#enter({ name: "Playing", ignoresBuffering: false });
    this.#stateChanged(sessionId, "Ready");
  }

  #readyToPause(sessionId: string, report: Report, { cameFrom }: Waiting): void {
    if (Math.abs(this.#positionTicks - this.#withinFilm(report.positionTicks)) > TOLERANCE_TICKS) return this.#correct(sessionId);
    this.#setBuffering(sessionId, false);
    if (this.#isWaitingForSomebody) return;
    // Jellyfin adds the time of the wait to the position here, although nobody was playing.
    if (cameFrom === "Playing") return this.#pauseAll(sessionId);
    this.#enter({ name: "Paused" });
    if (cameFrom !== "Paused") return;
    this.#command(sessionId, "all", "Pause");
    this.#stateChanged(sessionId, "Ready");
  }

  #correct(sessionId: string): void {
    this.#setBuffering(sessionId, true);
    this.#command(sessionId, "self", "Seek");
    this.#stateChanged(sessionId, "Ready");
  }

  // Queue

  /** Another title, for which everybody has to get ready. */
  #change(sessionId: string, reason: QueueReason, change: () => boolean): void {
    const before = this.#state.name;
    const waiting = this.#wait();
    waiting.resumes = true;
    waiting.hasJumped = change();
    if (waiting.hasJumped) {
      this.#queueChanged(sessionId, reason);
      return this.#setAllBuffering(true);
    }
    // Nobody hears about the failure. A group that was waiting ends up idle.
    this.#enter(before === "Playing" ? { name: "Playing", ignoresBuffering: false } : before === "Paused" ? { name: "Paused" } : { name: "Idle" });
  }

  #replaceQueue(itemIds: readonly string[], index: number, positionTicks: number): boolean {
    if (itemIds[index] === undefined || !this.#canAllSee(itemIds)) return false;
    this.#queue.replace(itemIds, index);
    this.#restart();
    this.#positionTicks = positionTicks;
    return true;
  }

  #step(sessionId: string, action: "NextItem" | "PreviousItem", playlistItemId: string): void {
    // Two members often ask for the next episode at the same time. Only the first counts. As in
    // Jellyfin the group waits after the second, although nobody is loading.
    if (playlistItemId !== (this.#queue.playing?.PlaylistItemId ?? NO_ID)) {
      this.#wait().resumes = true;
      return;
    }
    this.#change(sessionId, action, () => {
      const hasMoved = this.#queue.step(action === "NextItem" ? 1 : -1);
      if (hasMoved) this.#restart();
      return hasMoved;
    });
  }

  #remove(sessionId: string, request: Extract<GroupRequest, { action: "RemoveFromPlaylist" }>): void {
    let isPlayingRemoved = request.clearsPlaying;
    if (request.clearsAll) this.#queue.clear(request.clearsPlaying);
    else isPlayingRemoved = this.#queue.remove(request.playlistItemIds);
    if (isPlayingRemoved) this.#restart();
    this.#queueChanged(sessionId, "RemoveItems");
    if (isPlayingRemoved && !this.#queue.playing) this.#stop(sessionId);
  }

  #queueChanged(sessionId: string, reason: QueueReason): void {
    this.#queue.changedAt = this.#context.clock.now();
    this.#sendQueue(sessionId, "all", reason);
  }

  // Messages

  #sendQueue(sessionId: string, recipients: Recipients, reason: QueueReason): void {
    const isPlaying = this.#state.name === "Playing";
    this.#update(sessionId, recipients, "PlayQueue", {
      Reason: reason, LastUpdate: toIso(this.#queue.changedAt), Playlist: this.#queue.entries, PlayingItemIndex: this.#queue.playingIndex,
      StartPositionTicks: this.#positionTicks + (isPlaying ? this.#elapsedTicks(this.#context.clock.now()) : 0),
      IsPlaying: isPlaying, ShuffleMode: this.#queue.shuffle, RepeatMode: this.#queue.repeat,
    });
  }

  #stateChanged(sessionId: string, reason: GroupRequest["action"]): void {
    this.#update(sessionId, "all", "StateUpdate", { State: this.#state.name, Reason: reason });
  }

  #command(sessionId: string, recipients: Recipients, command: CommandName, when = this.#since): void {
    this.#send(sessionId, recipients, "SyncPlayCommand", {
      GroupId: this.id, PlaylistItemId: this.#queue.playing?.PlaylistItemId ?? NO_ID, When: toIso(when),
      PositionTicks: this.#positionTicks, Command: command, EmittedAt: toIso(this.#context.clock.now()),
    });
  }

  #update(sessionId: string, recipients: Recipients, type: string, data: unknown): void {
    this.#send(sessionId, recipients, "SyncPlayGroupUpdate", { GroupId: this.id, Type: type, Data: data });
  }

  #send(sessionId: string, recipients: Recipients, type: "SyncPlayCommand" | "SyncPlayGroupUpdate", data: unknown): void {
    const members = [...this.#members.values()].filter((member) =>
      recipients === "ready" ? !member.isBuffering : recipients === "others" ? member.sessionId !== sessionId : true);
    for (const id of recipients === "self" ? [sessionId] : members.map((member) => member.sessionId)) this.#context.send(id, type, data);
  }
}
