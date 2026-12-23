import { idOf } from "./ids.ts";
import { ITEMS } from "./library.ts";
import type { Item } from "./library.ts";
import type { Parameters } from "./parameters.ts";
import type { UserDataStore } from "./user-data.ts";

const SORT_KEYS: Readonly<Record<string, (item: Item) => string | number>> = {
  sortname: (item) => item.name.replace(/^(The|A) /, ""),
  datecreated: (item) => item.addedAt,
  premieredate: (item) => item.year,
  productionyear: (item) => item.year,
  communityrating: (item) => item.rating,
  random: (item) => idOf(`${item.id}${Date.now()}`),
};

function compare(a: string | number, b: string | number): number {
  return typeof a === "number" && typeof b === "number" ? a - b : String(a).localeCompare(String(b));
}

/** `GET /Items` */
export function queryItems(parameters: Parameters, users: UserDataStore): Item[] {
  const types = parameters.list("IncludeItemTypes").map((type) => type.toLowerCase());
  const genres = parameters.list("Genres", "|");
  const parentId = parameters.get("ParentId")?.replaceAll("-", "");
  const search = parameters.get("SearchTerm")?.toLowerCase();
  const favorite = parameters.flag("IsFavorite");
  const played = parameters.flag("IsPlayed");
  const items = ITEMS.filter((item) =>
    (types.length === 0 || types.includes(item.type.toLowerCase()))
    && (!parentId || [item.libraryId, item.seriesId, item.seasonId].includes(parentId))
    && (genres.length === 0 || genres.some((genre) => item.genres.includes(genre)))
    && (!search || item.name.toLowerCase().includes(search))
    && (favorite === undefined || users.get(item).favorite === favorite)
    && (played === undefined || users.isPlayed(item) === played));

  const keys = parameters.list("SortBy").flatMap((name) => SORT_KEYS[name.toLowerCase()] ?? []);
  const direction = parameters.get("SortOrder")?.toLowerCase().startsWith("desc") ? -1 : 1;
  return items.sort((a, b) => direction * (keys.map((key) => compare(key(a), key(b))).find((result) => result !== 0) ?? 0));
}

export function page<T>(items: readonly T[], parameters: Parameters): T[] {
  const start = Number(parameters.get("StartIndex") ?? 0);
  const limit = parameters.get("Limit");
  return items.slice(start, limit === undefined ? undefined : start + Number(limit));
}
