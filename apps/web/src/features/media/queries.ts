import type { ItemQuery, MediaApi } from "@maggi-stream/core";
import { keepPreviousData, queryOptions, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi } from "../../platform/platform.ts";

/** Everything below this key depends on the signed-in user and is refreshed together. */
export const mediaKey = ["media"] as const;

export const mediaQueries = (api: MediaApi) => ({
  libraries: () => queryOptions({ queryKey: [...mediaKey, "libraries"], queryFn: () => api.libraries(), staleTime: Infinity }),
  resume: () => queryOptions({ queryKey: [...mediaKey, "resume"], queryFn: () => api.resume(12) }),
  nextUp: () => queryOptions({ queryKey: [...mediaKey, "next-up"], queryFn: () => api.nextUp(12) }),
  latest: (libraryId: string) =>
    queryOptions({ queryKey: [...mediaKey, "latest", libraryId], queryFn: () => api.latest(libraryId, 16) }),
  items: (query: ItemQuery) => queryOptions({ queryKey: [...mediaKey, "items", query], queryFn: () => api.items(query) }),
  genres: (libraryId: string) =>
    queryOptions({ queryKey: [...mediaKey, "genres", libraryId], queryFn: () => api.genres(libraryId), staleTime: Infinity }),
  item: (id: string) => queryOptions({ queryKey: [...mediaKey, "item", id], queryFn: () => api.item(id) }),
  seasons: (seriesId: string) =>
    queryOptions({ queryKey: [...mediaKey, "seasons", seriesId], queryFn: () => api.seasons(seriesId) }),
  episodes: (seriesId: string, seasonId: string) =>
    queryOptions({
      queryKey: [...mediaKey, "episodes", seriesId, seasonId],
      queryFn: () => api.episodes(seriesId, seasonId),
      placeholderData: keepPreviousData,
    }),
  similar: (id: string) => queryOptions({ queryKey: [...mediaKey, "similar", id], queryFn: () => api.similar(id, 16) }),
});

export const useMediaQueries = () => mediaQueries(useApi());

export const useLibraries = () => useQuery(useMediaQueries().libraries());

/** Marks an item and shows the new state right away. */
export function useItemFlag(flag: "favorite" | "played", item: { id: string; favorite: boolean; played: boolean }) {
  const api = useApi();
  const queryClient = useQueryClient();
  const mutation = useMutation({
    mutationFn: (value: boolean) => (flag === "favorite" ? api.setFavorite(item.id, value) : api.setPlayed(item.id, value)),
    onSettled: () => queryClient.invalidateQueries({ queryKey: mediaKey }),
  });
  return {
    value: mutation.isPending ? mutation.variables : item[flag],
    toggle: () => mutation.mutate(!item[flag]),
    failed: mutation.isError,
  };
}
