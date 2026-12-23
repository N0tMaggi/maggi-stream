import { childrenOf, findItem, ITEMS, secondsOf } from "./library.ts";
import type { Item } from "./library.ts";

export interface UserData {
  positionSeconds: number;
  played: boolean;
  favorite: boolean;
  playedAt: number;
}

/** Same thresholds as a default Jellyfin installation. */
const MIN_RESUME = 0.05;
const MAX_RESUME = 0.9;

/** Watch state of the only user. Lives in memory and starts with a few entries. */
export class UserDataStore {
  readonly #data = new Map<string, UserData>();

  constructor() {
    const films = ITEMS.filter((item) => item.type === "Movie");
    const episodes = (series: number): Item[] =>
      childrenOf(ITEMS.filter((item) => item.type === "Series")[series]?.id ?? "", "Episode");
    films.slice(0, 3).forEach((film, index) => this.#start(film, 0.25 + index * 0.2, index));
    films.slice(5, 7).forEach((film) => this.setPlayed(film, true));
    films.slice(2, 5).forEach((film) => this.setFavorite(film, true));
    episodes(0).slice(0, 2).forEach((episode) => this.setPlayed(episode, true));
    episodes(1).slice(0, 1).forEach((episode) => this.setPlayed(episode, true));
    episodes(2).slice(0, 1).forEach((episode) => this.#start(episode, 0.5, 4));
  }

  get(item: Item): UserData {
    return this.#data.get(item.id) ?? { positionSeconds: 0, played: false, favorite: false, playedAt: 0 };
  }

  isPlayed(item: Item): boolean {
    return item.type === "Series" || item.type === "Season" ? this.unplayedCount(item) === 0 : this.get(item).played;
  }

  unplayedCount(item: Item): number {
    return childrenOf(item.id, "Episode").filter((episode) => !this.get(episode).played).length;
  }

  setFavorite(item: Item, favorite: boolean): void {
    this.#update(item, { favorite });
  }

  setPlayed(item: Item, played: boolean): void {
    const targets = item.type === "Series" || item.type === "Season" ? childrenOf(item.id, "Episode") : [item];
    for (const target of targets) this.#update(target, { played, positionSeconds: 0, playedAt: Date.now() });
  }

  /** Called at the end of playback, where Jellyfin decides between resume and played. */
  stop(itemId: string, positionSeconds: number): void {
    const item = findItem(itemId);
    if (!item) return;
    const progress = positionSeconds / secondsOf(item);
    if (progress > MAX_RESUME) this.setPlayed(item, true);
    else this.#update(item, { positionSeconds: progress < MIN_RESUME ? 0 : positionSeconds, playedAt: Date.now() });
  }

  resumable(): Item[] {
    return ITEMS.filter((item) => this.get(item).positionSeconds > 0).sort((a, b) => this.get(b).playedAt - this.get(a).playedAt);
  }

  nextUp(includeStarted: boolean): Item[] {
    return ITEMS.filter((item) => item.type === "Series").flatMap((series) => {
      const episodes = childrenOf(series.id, "Episode");
      const next = episodes[episodes.findLastIndex((episode) => this.get(episode).played) + 1];
      const isStarted = episodes.some((episode) => this.get(episode).played);
      return next && isStarted && (includeStarted || this.get(next).positionSeconds === 0) ? [next] : [];
    });
  }

  #start(item: Item, progress: number, daysAgo: number): void {
    this.#update(item, { positionSeconds: secondsOf(item) * progress, playedAt: Date.now() - daysAgo * 86_400_000 });
  }

  #update(item: Item, changes: Partial<UserData>): void {
    this.#data.set(item.id, { ...this.get(item), ...changes });
  }
}
