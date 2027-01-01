import { randomUUID } from "node:crypto";

export type RepeatMode = "RepeatOne" | "RepeatAll" | "RepeatNone";
export type ShuffleMode = "Sorted" | "Shuffle";

export const NO_ID = "0".repeat(32);
/** Ids without dashes, as Jellyfin writes them. */
export const newId = (): string => randomUUID().replaceAll("-", "");

/** The same title can be in the queue twice, so every place has an id of its own. */
export interface QueueEntry {
  ItemId: string;
  PlaylistItemId: string;
}

function shuffled(entries: readonly QueueEntry[]): QueueEntry[] {
  return entries.map((entry) => ({ entry, order: Math.random() })).sort((a, b) => a.order - b.order).map(({ entry }) => entry);
}

export class PlayQueue {
  repeat: RepeatMode = "RepeatNone";
  changedAt = 0;
  #sorted: QueueEntry[] = [];
  /** Only while shuffled. */
  #shuffled: QueueEntry[] | null = null;
  #playing: QueueEntry | null = null;

  get entries(): readonly QueueEntry[] {
    return this.#shuffled ?? this.#sorted;
  }

  get shuffle(): ShuffleMode {
    return this.#shuffled ? "Shuffle" : "Sorted";
  }

  get playing(): QueueEntry | null {
    return this.#playing;
  }

  get playingIndex(): number {
    return this.#playing ? this.entries.indexOf(this.#playing) : -1;
  }

  /** A new queue, with repeat and shuffle off. */
  replace(itemIds: readonly string[], index: number): void {
    this.#sorted = itemIds.map((ItemId) => ({ ItemId, PlaylistItemId: newId() }));
    this.#shuffled = null;
    this.repeat = "RepeatNone";
    this.#playing = this.#sorted[index] ?? null;
  }

  add(itemIds: readonly string[], isNext: boolean): void {
    const added = itemIds.map((ItemId) => ({ ItemId, PlaylistItemId: newId() }));
    for (const list of [this.#sorted, this.#shuffled]) {
      if (!list) continue;
      const place = isNext ? (this.#playing ? list.indexOf(this.#playing) : -1) + 1 : list.length;
      list.splice(place, 0, ...added);
    }
  }

  select(playlistItemId: string): boolean {
    this.#playing = this.entries.find(({ PlaylistItemId }) => PlaylistItemId === playlistItemId) ?? null;
    return this.#playing !== null;
  }

  clear(withPlaying: boolean): void {
    if (withPlaying) this.#playing = null;
    this.#sorted = this.#playing ? [this.#playing] : [];
    if (this.#shuffled) this.#shuffled = [...this.#sorted];
  }

  /** True if the playing title was one of them. Then the one before it is next, or the first. */
  remove(playlistItemIds: readonly string[]): boolean {
    const stays = ({ PlaylistItemId }: QueueEntry): boolean => !playlistItemIds.includes(PlaylistItemId);
    const before = this.entries.slice(0, Math.max(this.playingIndex, 0)).filter(stays).at(-1);
    this.#sorted = this.#sorted.filter(stays);
    this.#shuffled &&= this.#shuffled.filter(stays);
    if (!this.#playing || stays(this.#playing)) return false;
    this.#playing = before ?? this.entries[0] ?? null;
    return true;
  }

  move(playlistItemId: string, index: number): boolean {
    const list = this.#shuffled ?? this.#sorted;
    const from = list.findIndex(({ PlaylistItemId }) => PlaylistItemId === playlistItemId);
    if (from < 0) return false;
    list.splice(Math.max(index, 0), 0, ...list.splice(from, 1));
    return true;
  }

  /** The playing title comes first, so that all others are still ahead. */
  setShuffle(mode: ShuffleMode): void {
    const playing = this.#playing;
    this.#shuffled = mode === "Sorted" ? null
      : playing ? [playing, ...shuffled(this.entries.filter((entry) => entry !== playing))]
        : shuffled(this.entries);
  }

  /** False at the end of the queue. */
  step(direction: 1 | -1): boolean {
    const { entries } = this;
    if (entries.length === 0) return false;
    if (this.repeat === "RepeatOne") return this.#playing !== null;
    const next = entries[this.playingIndex + direction >= 0 ? this.playingIndex + direction : entries.length];
    if (next) {
      this.#playing = next;
      return true;
    }
    const isRepeating = this.repeat === "RepeatAll";
    const isForward = direction === 1;
    this.#playing = (isForward === isRepeating ? entries[0] : entries.at(-1)) ?? null;
    return isRepeating;
  }
}
