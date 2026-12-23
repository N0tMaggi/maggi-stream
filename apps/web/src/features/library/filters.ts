import type { ItemQuery } from "@maggi-stream/core";
import { useSearchParams } from "react-router";

type Sort = "name" | "added" | "released" | "rating";

interface SortOption {
  value: string;
  label: string;
  sort: Sort;
  descending: boolean;
}

const NAME_SORT: SortOption = { value: "name", label: "Name", sort: "name", descending: false };

export const SORT_OPTIONS: readonly SortOption[] = [
  NAME_SORT,
  { value: "name-desc", label: "Name, Z to A", sort: "name", descending: true },
  { value: "added", label: "Recently added", sort: "added", descending: true },
  { value: "released", label: "Newest release", sort: "released", descending: true },
  { value: "released-asc", label: "Oldest release", sort: "released", descending: false },
  { value: "rating", label: "Best rated", sort: "rating", descending: true },
];

export interface Filters {
  sort: string;
  genre: string;
  unplayed: boolean;
  favorite: boolean;
}

export function readFilters(params: URLSearchParams): Filters {
  const sort = SORT_OPTIONS.find((option) => option.value === params.get("sort")) ?? NAME_SORT;
  return {
    sort: sort.value,
    genre: params.get("genre") ?? "",
    unplayed: params.get("unplayed") === "1",
    favorite: params.get("favorite") === "1",
  };
}

/** Only what differs from the default ends up in the URL. */
export function writeFilters(filters: Filters): URLSearchParams {
  const params = new URLSearchParams();
  if (filters.sort !== NAME_SORT.value) params.set("sort", filters.sort);
  if (filters.genre) params.set("genre", filters.genre);
  if (filters.unplayed) params.set("unplayed", "1");
  if (filters.favorite) params.set("favorite", "1");
  return params;
}

export function filterQuery(filters: Filters): ItemQuery {
  const { sort, descending } = SORT_OPTIONS.find((option) => option.value === filters.sort) ?? NAME_SORT;
  return {
    sort,
    descending,
    ...(filters.genre && { genre: filters.genre }),
    ...(filters.unplayed && { unplayed: true }),
    ...(filters.favorite && { favorite: true }),
  };
}

export function useFilters() {
  const [params, setParams] = useSearchParams();
  const filters = readFilters(params);
  return {
    filters,
    active: Boolean(filters.genre || filters.unplayed || filters.favorite),
    change: (change: Partial<Filters>) => setParams(writeFilters({ ...filters, ...change }), { replace: true }),
    clear: () => setParams(writeFilters({ ...filters, genre: "", unplayed: false, favorite: false }), { replace: true }),
  };
}
