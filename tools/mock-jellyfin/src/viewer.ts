import { randomUUID } from "node:crypto";
import { Clock, parseIso, TICKS_PER_MS, toIso } from "./clock.ts";
import { ClockComparison } from "./viewer-clock.ts";
import { SimulatedFilm } from "./viewer-film.ts";

export interface ViewerOptions {
  server: string;
  user: string;
  password: string;
  device: string;
  /** How long a title takes to load, and a jump inside of it. */
  loadSeconds?: number;
  seekSeconds?: number;
  /** Runs out of data once at this position, for so long. */
  stallAtSeconds?: number;
  stallSeconds?: number;
  /** How far the own clock is off. */
  clockOffSeconds?: number;
  onEvent?: (event: string, details: Record<string, unknown>) => void;
}

export interface GroupInfo {
  GroupId: string;
  GroupName: string;
  State: string;
  Participants: string[];
}

interface QueueUpdate {
  Reason: string;
  LastUpdate: string;
  Playlist: { ItemId: string; PlaylistItemId: string }[];
  PlayingItemIndex: number;
  StartPositionTicks: number;
}

interface Command {
  Command: "Unpause" | "Pause" | "Stop" | "Seek";
  PlaylistItemId: string;
  When: string;
  PositionTicks?: number;
}

interface Item {
  Id: string;
  Name: string;
  Type: string;
  SeriesId?: string;
  RunTimeTicks?: number;
}

/** The first measurements come quickly, later ones only notice a clock that moves. */
const QUICK_MEASUREMENTS = 4;
const QUICK_MS = 250;
const SLOW_MS = 10_000;
const RECONNECT_MS = 1000;
const TICK_MS = 20;
const LOOK_MS = 10;
/** The film of this viewer runs exactly, so more than this means that the clocks were compared better. */
const MAX_DRIFT_MS = 20;
/** These mean that everybody gets ready, even if the title is the one that is open already. */
const RELOADING = ["NewPlaylist", "SetCurrentItem", "NextItem", "PreviousItem"];

const sleep = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));
const plain = (id: string): string => id.replaceAll("-", "").toLowerCase();
const seconds = (ms: number): number => Math.round(ms) / 1000;

/** A second viewer for tests: does what a good client does in a group of Jellyfin's SyncPlay, with a simulated film. */
export class Viewer {
  readonly #options: ViewerOptions;
  readonly #clock: Clock;
  readonly #comparison = new ClockComparison();
  readonly #deviceId: string;
  #token = "";
  #socket: WebSocket | null = null;
  #keepAlive: NodeJS.Timeout | undefined;
  #ticker: NodeJS.Timeout | undefined;
  #isStopped = false;
  #group: GroupInfo | null = null;
  #state = "";
  #queue: QueueUpdate | null = null;
  #film: SimulatedFilm | null = null;
  #title = "";
  #playlistItemId = "";
  #isBusy = false;
  #hasStalled = false;
  #hasEnded = false;
  /** Changes with every new title, jump or stop, so that an older one does not go on. */
  #work = 0;
  /** What the group does, and when it was told to, in the time of the server. */
  #command: { name: Command["Command"]; when: number; positionMs: number } | null = null;
  #scheduled: NodeJS.Timeout | undefined;

  constructor(options: ViewerOptions) {
    this.#options = options;
    this.#clock = new Clock((options.clockOffSeconds ?? 0) * 1000);
    this.#deviceId = `together-client-${options.device}`;
  }

  get group(): GroupInfo | null {
    return this.#group;
  }

  get state(): string {
    return this.#state;
  }

  get offsetMs(): number {
    return this.#comparison.offsetMs;
  }

  /** The own idea of the time on the server. */
  get serverTime(): number {
    return this.#clock.now() + this.#comparison.offsetMs;
  }

  get position(): { seconds: number; isPlaying: boolean; offBySeconds: number | null; title: string } | null {
    if (!this.#film) return null;
    const expected = this.#expectedMs();
    return {
      title: this.#title, seconds: seconds(this.#film.positionMs), isPlaying: this.#film.isPlaying,
      offBySeconds: expected === null ? null : seconds(this.#film.positionMs - expected),
    };
  }

  async start(): Promise<void> {
    const { user, password } = this.#options;
    const response = await this.#request("POST", "/Users/AuthenticateByName", { Username: user, Pw: password });
    if (!response.ok) throw new Error(`Signing in failed with status ${response.status}.`);
    this.#token = ((await response.json()) as { AccessToken: string }).AccessToken;
    await this.#measure();
    void this.#keepMeasuring();
    await this.#connect();
    this.#ticker = setInterval(() => this.#tick(), TICK_MS);
  }

  /** Leaves and closes everything. */
  async stop(): Promise<void> {
    if (this.#group) await this.leave().catch(() => {});
    this.#isStopped = true;
    clearInterval(this.#ticker);
    clearInterval(this.#keepAlive);
    clearTimeout(this.#scheduled);
    this.#work++;
    this.#socket?.close();
  }

  async groups(): Promise<GroupInfo[]> {
    const response = await this.#request("GET", "/SyncPlay/List");
    if (!response.ok) throw new Error(`The list of groups failed with status ${response.status}.`);
    return (await response.json()) as GroupInfo[];
  }

  async create(name: string): Promise<void> {
    await this.ask("New", { GroupName: name });
    await this.until(() => this.#group !== null);
  }

  async join(groupId: string): Promise<void> {
    await this.ask("Join", { GroupId: groupId });
    await this.until(() => this.#group !== null);
  }

  async leave(): Promise<void> {
    await this.ask("Leave");
    this.#leaveLocally();
  }

  /** Opens a title by id or name for the whole group. Episodes bring the ones after them. */
  async open(title: string, startSeconds = 0): Promise<void> {
    const item = await this.#findItem(title);
    let queue = [item.Id];
    if (item.Type === "Episode" && item.SeriesId) {
      const response = await this.#request("GET", `/Shows/${item.SeriesId}/Episodes`);
      const { Items } = (await response.json()) as { Items: Item[] };
      const index = Items.findIndex(({ Id }) => plain(Id) === plain(item.Id));
      if (index >= 0) queue = Items.slice(index).map(({ Id }) => Id);
    }
    await this.ask("SetNewQueue", { PlayingQueue: queue, PlayingItemPosition: 0, StartPositionTicks: Math.round(startSeconds * 1000) * TICKS_PER_MS });
  }

  play = (): Promise<void> => this.ask("Unpause");
  pause = (): Promise<void> => this.ask("Pause");
  seek = (to: number): Promise<void> => this.ask("Seek", { PositionTicks: Math.round(to * 1000) * TICKS_PER_MS });
  next = (): Promise<void> => this.ask("NextItem", { PlaylistItemId: this.#playlistItemId });
  previous = (): Promise<void> => this.ask("PreviousItem", { PlaylistItemId: this.#playlistItemId });

  /** Any request to `/SyncPlay`. Fails if the server refuses it. */
  async ask(name: string, body?: unknown): Promise<void> {
    const response = await this.#request("POST", `/SyncPlay/${name}`, body);
    await response.arrayBuffer();
    if (!response.ok) throw new Error(`${name} failed with status ${response.status}.`);
  }

  /** Waits until something is true, also about another viewer. */
  async until(condition: () => boolean, timeoutMs = 10_000): Promise<void> {
    const end = performance.now() + timeoutMs;
    while (!condition()) {
      if (performance.now() > end) throw new Error("It did not happen in time.");
      await sleep(LOOK_MS);
    }
  }

  // Connection

  #request(method: string, path: string, body?: unknown): Promise<Response> {
    return fetch(new URL(path, this.#options.server), {
      method,
      headers: { Authorization: this.#authorization(), ...(body !== undefined && { "Content-Type": "application/json" }) },
      ...(body !== undefined && { body: JSON.stringify(body) }),
    });
  }

  #authorization(): string {
    const token = this.#token ? `, Token="${this.#token}"` : "";
    const device = encodeURIComponent(this.#options.device);
    return `MediaBrowser Client="Together Client", Device="${device}", DeviceId="${encodeURIComponent(this.#deviceId)}", Version="1.0.0"${token}`;
  }

  /** Resolves once the server has greeted this viewer. */
  async #connect(): Promise<void> {
    const url = new URL("/socket", this.#options.server);
    url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
    const socket = new WebSocket(url, { headers: { Authorization: this.#authorization() } });
    this.#socket = socket;
    socket.addEventListener("close", () => void this.#reconnect(socket));
    await new Promise<void>((resolve, reject) => {
      socket.addEventListener("error", () => reject(new Error("The web socket did not open.")));
      socket.addEventListener("message", ({ data }) => {
        this.#receive(JSON.parse(String(data)) as { MessageType: string; Data?: unknown });
        resolve();
      });
    });
    this.#emit("connected");
  }

  async #reconnect(lost: WebSocket): Promise<void> {
    if (this.#isStopped || this.#socket !== lost) return;
    clearInterval(this.#keepAlive);
    this.#emit("disconnected");
    await sleep(RECONNECT_MS);
    if (this.#isStopped) return;
    try {
      await this.#connect();
      // The server has removed this viewer from the group together with the connection.
      if (this.#group) await this.ask("Join", { GroupId: this.#group.GroupId });
    } catch (error) {
      // A socket that failed to open closes, too, so this comes back here.
      this.#emit("problem", { message: String(error) });
    }
  }

  async #measure(): Promise<void> {
    const sent = this.#clock.now();
    const response = await this.#request("GET", "/GetUtcTime");
    const arrived = this.#clock.now();
    const body = (await response.json()) as { RequestReceptionTime: string; ResponseTransmissionTime: string };
    this.#comparison.add({ sent, received: parseIso(body.RequestReceptionTime) ?? NaN, answered: parseIso(body.ResponseTransmissionTime) ?? NaN, arrived });
  }

  async #keepMeasuring(): Promise<void> {
    for (let count = 1; !this.#isStopped; count++) {
      const pause = sleep(count < QUICK_MEASUREMENTS ? QUICK_MS : SLOW_MS);
      try {
        if (count > 1) await this.#measure();
        this.#emit("clock", { offsetMs: Math.round(this.offsetMs * 10) / 10, pingMs: Math.round(this.#comparison.pingMs * 10) / 10 });
        if (this.#group) await this.#sendPing();
      } catch (error) {
        this.#emit("problem", { message: String(error) });
      }
      await pause;
    }
  }

  #sendPing = (): Promise<void> => this.ask("Ping", { Ping: Math.round(this.#comparison.pingMs) });

  // Messages

  #receive({ MessageType, Data }: { MessageType: string; Data?: unknown }): void {
    if (MessageType === "ForceKeepAlive") {
      clearInterval(this.#keepAlive);
      const send = (): void => this.#socket?.send(JSON.stringify({ MessageType: "KeepAlive" }));
      this.#keepAlive = setInterval(send, (Number(Data) * 1000) / 2);
      // A repeated one means that the server is about to give up.
      if (this.#socket?.readyState === WebSocket.OPEN) send();
    } else if (MessageType === "SyncPlayCommand") {
      this.#schedule(Data as Command);
    } else if (MessageType === "SyncPlayGroupUpdate") {
      this.#update(Data as { GroupId: string; Type: string; Data: unknown });
    }
  }

  #update({ Type, Data }: { Type: string; Data: unknown }): void {
    switch (Type) {
      case "GroupJoined":
        this.#group = Data as GroupInfo;
        this.#state = this.#group.State;
        this.#sendPing().catch(() => {});
        return this.#emit("joined", { name: this.#group.GroupName, participants: this.#group.Participants, state: this.#state });
      case "GroupLeft":
      case "NotInGroup":
      case "GroupDoesNotExist":
        this.#leaveLocally();
        return this.#emit("left", { reason: Type });
      case "StateUpdate": {
        const { State, Reason } = Data as { State: string; Reason: string };
        this.#state = State;
        return this.#emit("state", { state: State, reason: Reason });
      }
      case "PlayQueue":
        return this.#updateQueue(Data as QueueUpdate);
      case "UserJoined":
      case "UserLeft":
        return this.#emit(Type === "UserJoined" ? "user-joined" : "user-left", { name: Data });
      default:
        return this.#emit("problem", { message: Type });
    }
  }

  #leaveLocally(): void {
    this.#group = null;
    this.#state = "";
    this.#queue = null;
    this.#unload();
  }

  #unload(): void {
    this.#work++;
    clearTimeout(this.#scheduled);
    this.#film = null;
    this.#command = null;
    this.#title = "";
    this.#playlistItemId = "";
    this.#isBusy = false;
  }

  #updateQueue(queue: QueueUpdate): void {
    if (this.#queue && (parseIso(queue.LastUpdate) ?? 0) < (parseIso(this.#queue.LastUpdate) ?? 0)) return;
    this.#queue = queue;
    const playing = queue.Playlist[queue.PlayingItemIndex];
    this.#emit("queue", { reason: queue.Reason, index: queue.PlayingItemIndex, length: queue.Playlist.length, start: seconds(queue.StartPositionTicks / TICKS_PER_MS) });
    if (!playing) return;
    if (playing.PlaylistItemId === this.#playlistItemId && !RELOADING.includes(queue.Reason)) return;
    this.#load(playing, queue.StartPositionTicks / TICKS_PER_MS).catch((error: unknown) => this.#emit("problem", { message: String(error) }));
  }

  async #load({ ItemId, PlaylistItemId }: QueueUpdate["Playlist"][number], startMs: number): Promise<void> {
    const isOpen = this.#film !== null && this.#playlistItemId === PlaylistItemId;
    if (isOpen) return this.#moveTo(startMs);
    this.#unload();
    const work = this.#work;
    this.#playlistItemId = PlaylistItemId;
    this.#isBusy = true;
    this.#hasStalled = false;
    this.#hasEnded = false;
    const loaded = sleep((this.#options.loadSeconds ?? 0.2) * 1000);
    const item = (await (await this.#request("GET", `/Items/${ItemId}`)).json()) as Item;
    if (work !== this.#work) return;
    this.#title = item.Name;
    this.#emit("loading", { title: item.Name });
    await loaded;
    if (work !== this.#work) return;
    this.#film = new SimulatedFilm((item.RunTimeTicks ?? 0) / TICKS_PER_MS, () => this.#clock.monotonic());
    this.#film.seek(startMs);
    await this.#reportReady();
  }

  /** Jumps, which takes a moment, and then says that this viewer is ready. */
  async #moveTo(positionMs: number): Promise<void> {
    const work = ++this.#work;
    this.#film?.pause();
    this.#film?.seek(positionMs);
    this.#isBusy = true;
    this.#hasEnded = false;
    await sleep((this.#options.seekSeconds ?? 0.1) * 1000);
    if (work === this.#work) await this.#reportReady();
  }

  #reportReady(): Promise<void> {
    this.#isBusy = false;
    return this.#report("Ready");
  }

  async #report(name: "Ready" | "Buffering"): Promise<void> {
    const film = this.#film;
    if (!film || !this.#group) return;
    const body = {
      When: toIso(this.serverTime), PositionTicks: Math.round(film.positionMs * TICKS_PER_MS), IsPlaying: film.isPlaying, PlaylistItemId: this.#playlistItemId,
    };
    this.#emit(name.toLowerCase());
    await this.ask(name, body);
  }

  // Film

  #schedule(command: Command): void {
    const when = parseIso(command.When) ?? this.serverTime;
    const positionMs = (command.PositionTicks ?? 0) / TICKS_PER_MS;
    this.#emit("command", { command: command.Command, inSeconds: seconds(when - this.serverTime), to: seconds(positionMs) });
    // A command for another title is too late or too early. The server sends it again after "Ready".
    if (command.Command !== "Stop" && command.PlaylistItemId !== this.#playlistItemId) return;
    clearTimeout(this.#scheduled);
    const run = (): void => this.#run(command.Command, when, positionMs);
    const waitMs = when - this.serverTime;
    if (waitMs > 0) this.#scheduled = setTimeout(run, waitMs);
    else run();
  }

  #run(name: Command["Command"], when: number, positionMs: number): void {
    const film = this.#film;
    if (name === "Stop") {
      this.#unload();
      return this.#emit("stopped");
    }
    // Still loading. What to do comes again after "Ready".
    if (!film) return;
    this.#command = { name, when, positionMs };
    if (name === "Seek") {
      this.#moveTo(positionMs).catch((error: unknown) => this.#emit("problem", { message: String(error) }));
    } else if (name === "Pause") {
      film.pause();
      film.seek(positionMs);
      this.#emit("paused");
    } else if (!this.#isBusy) {
      film.seek(this.#expectedMs() ?? positionMs);
      film.play();
      this.#emit("playing");
    }
  }

  /** Where the group is now. `null` while that is not known. */
  #expectedMs(): number | null {
    if (!this.#command || !this.#film) return null;
    const { name, when, positionMs } = this.#command;
    return Math.min(positionMs + (name === "Unpause" ? Math.max(this.serverTime - when, 0) : 0), this.#film.runTimeMs);
  }

  #tick(): void {
    const film = this.#film;
    if (!film || this.#isBusy || !film.isPlaying) return;
    const { stallAtSeconds, stallSeconds = 3 } = this.#options;
    if (stallAtSeconds !== undefined && !this.#hasStalled && film.positionMs >= stallAtSeconds * 1000) {
      this.#hasStalled = true;
      this.#stall(stallSeconds).catch((error: unknown) => this.#emit("problem", { message: String(error) }));
      return;
    }
    if (film.positionMs >= film.runTimeMs) {
      film.pause();
      this.#end();
      return;
    }
    const expected = this.#expectedMs();
    if (expected !== null && Math.abs(film.positionMs - expected) > MAX_DRIFT_MS) {
      this.#emit("corrected", { by: seconds(expected - film.positionMs) });
      film.seek(expected);
    }
  }

  async #stall(duration: number): Promise<void> {
    const work = ++this.#work;
    const report = this.#report("Buffering");
    this.#film?.pause();
    this.#isBusy = true;
    await report;
    await sleep(duration * 1000);
    if (work === this.#work) await this.#reportReady();
  }

  #end(): void {
    if (this.#hasEnded) return;
    this.#hasEnded = true;
    this.#emit("ended");
    const { PlayingItemIndex = 0, Playlist = [] } = this.#queue ?? {};
    if (PlayingItemIndex + 1 < Playlist.length) this.next().catch((error: unknown) => this.#emit("problem", { message: String(error) }));
  }

  async #findItem(title: string): Promise<Item> {
    const isId = /^[0-9a-f-]{32,36}$/i.test(title);
    const path = isId ? `/Items/${title}` : `/Items?Recursive=true&IncludeItemTypes=Movie,Episode&SearchTerm=${encodeURIComponent(title)}`;
    const response = await this.#request("GET", path);
    const body = response.ok ? ((await response.json()) as Item & { Items?: Item[] }) : null;
    const item = isId ? body : body?.Items?.find(({ Name }) => Name.toLowerCase() === title.toLowerCase());
    if (!item) throw new Error(`There is no title ${title}.`);
    return item;
  }

  #emit(event: string, details: Record<string, unknown> = {}): void {
    this.#options.onEvent?.(event, details);
  }
}

export const randomDevice = (): string => `viewer-${randomUUID().slice(0, 4)}`;
