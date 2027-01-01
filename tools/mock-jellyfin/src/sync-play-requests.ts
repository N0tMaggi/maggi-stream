import { parseIso } from "./clock.ts";
import type { GroupRequest, Report } from "./group.ts";
import { NO_ID } from "./play-queue.ts";

/** Something in the body that Jellyfin answers with 400. */
export class BadRequest extends Error {}

const GUID = /^\{?([0-9a-f]{8})-?([0-9a-f]{4})-?([0-9a-f]{4})-?([0-9a-f]{4})-?([0-9a-f]{12})\}?$/i;

/** Reads a body as strictly as ASP.NET does: names in any case, missing fields have a default, wrong types are an error. */
export class Fields {
  readonly #values: ReadonlyMap<string, unknown>;

  constructor(body: unknown) {
    if (typeof body !== "object" || body === null || Array.isArray(body)) throw new BadRequest("The body has to be an object.");
    this.#values = new Map(Object.entries(body).map(([name, value]) => [name.toLowerCase(), value]));
  }

  text(name: string): string {
    const value = this.#get(name) ?? "";
    return typeof value === "string" ? value : this.#fail(name);
  }

  integer(name: string): number {
    const value = this.#get(name) ?? 0;
    // Numbers may be text, but never have decimals.
    const number = typeof value === "string" && /^-?\d+$/.test(value) ? Number(value) : value;
    return Number.isSafeInteger(number) ? Number(number) : this.#fail(name);
  }

  flag(name: string): boolean {
    const value = this.#get(name) ?? false;
    return typeof value === "boolean" ? value : this.#fail(name);
  }

  time(name: string): number {
    const value = this.#get(name) ?? "0001-01-01T00:00:00Z";
    return (typeof value === "string" ? parseIso(value) : undefined) ?? this.#fail(name);
  }

  id(name: string): string {
    return this.#toId(name, this.#values.get(name.toLowerCase()) ?? NO_ID);
  }

  ids(name: string): string[] {
    const value = this.#get(name) ?? [];
    return Array.isArray(value) ? value.map((id) => this.#toId(name, id)) : this.#fail(name);
  }

  /** The first value is the default. Numbers count as well. */
  choice<T extends string>(name: string, values: readonly T[]): T {
    const value = this.#get(name) ?? 0;
    const choice = typeof value === "number" ? values[value] : values.find((candidate) => candidate.toLowerCase() === String(value).toLowerCase());
    return choice ?? this.#fail(name);
  }

  #get(name: string): unknown {
    const value = this.#values.get(name.toLowerCase());
    return value === null ? this.#fail(name) : value;
  }

  #toId(name: string, value: unknown): string {
    const parts = typeof value === "string" ? GUID.exec(value) : null;
    return parts ? parts.slice(1).join("").toLowerCase() : this.#fail(name);
  }

  #fail(name: string): never {
    throw new BadRequest(`The value of ${name} is not valid.`);
  }
}

const report = (fields: Fields): Report => ({
  when: fields.time("When"), positionTicks: fields.integer("PositionTicks"), isPlaying: fields.flag("IsPlaying"),
  playlistItemId: fields.id("PlaylistItemId"),
});

/** `POST /SyncPlay/{name}` for everything a member can ask of its group. */
export const REQUESTS: Readonly<Record<string, (fields: Fields) => GroupRequest>> = {
  SetNewQueue: (fields) => ({
    action: "Play", itemIds: fields.ids("PlayingQueue"), index: fields.integer("PlayingItemPosition"), positionTicks: fields.integer("StartPositionTicks"),
  }),
  SetPlaylistItem: (fields) => ({ action: "SetPlaylistItem", playlistItemId: fields.id("PlaylistItemId") }),
  RemoveFromPlaylist: (fields) => ({
    action: "RemoveFromPlaylist", playlistItemIds: fields.ids("PlaylistItemIds"), clearsAll: fields.flag("ClearPlaylist"),
    clearsPlaying: fields.flag("ClearPlayingItem"),
  }),
  MovePlaylistItem: (fields) => ({ action: "MovePlaylistItem", playlistItemId: fields.id("PlaylistItemId"), index: fields.integer("NewIndex") }),
  Queue: (fields) => ({ action: "Queue", itemIds: fields.ids("ItemIds"), isNext: fields.choice("Mode", ["Queue", "QueueNext"]) === "QueueNext" }),
  Unpause: () => ({ action: "Unpause" }),
  Pause: () => ({ action: "Pause" }),
  Stop: () => ({ action: "Stop" }),
  Seek: (fields) => ({ action: "Seek", positionTicks: fields.integer("PositionTicks") }),
  Buffering: (fields) => ({ action: "Buffer", ...report(fields) }),
  Ready: (fields) => ({ action: "Ready", ...report(fields) }),
  SetIgnoreWait: (fields) => ({ action: "IgnoreWait", ignoresWait: fields.flag("IgnoreWait") }),
  NextItem: (fields) => ({ action: "NextItem", playlistItemId: fields.id("PlaylistItemId") }),
  PreviousItem: (fields) => ({ action: "PreviousItem", playlistItemId: fields.id("PlaylistItemId") }),
  SetRepeatMode: (fields) => ({ action: "SetRepeatMode", mode: fields.choice("Mode", ["RepeatOne", "RepeatAll", "RepeatNone"]) }),
  SetShuffleMode: (fields) => ({ action: "SetShuffleMode", mode: fields.choice("Mode", ["Sorted", "Shuffle"]) }),
  Ping: (fields) => ({ action: "Ping", pingMs: fields.integer("Ping") }),
};
/** These have no body at all. */
export const WITHOUT_BODY: readonly string[] = ["Unpause", "Pause", "Stop"];
