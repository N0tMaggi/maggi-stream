import type { MediaItem } from "@maggi-stream/core";
import { useQuery } from "@tanstack/react-query";
import { useMediaQueries } from "../media/queries.ts";

/** The following episode, also across the end of a season. */
export function useNextEpisode(item: MediaItem): MediaItem | null {
  const queries = useMediaQueries();
  const seriesId = item.seriesId ?? "";
  const seasonId = item.seasonId ?? "";
  const isEpisode = item.kind === "episode" && seriesId !== "" && seasonId !== "";

  const episodes = useQuery({ ...queries.episodes(seriesId, seasonId), enabled: isEpisode });
  const index = episodes.data?.findIndex(({ id }) => id === item.id) ?? -1;
  const following = index >= 0 ? episodes.data?.[index + 1] : undefined;
  const isLast = index >= 0 && !following;

  const seasons = useQuery({ ...queries.seasons(seriesId), enabled: isEpisode && isLast });
  const seasonIndex = seasons.data?.findIndex(({ id }) => id === seasonId) ?? -1;
  const nextSeason = seasonIndex >= 0 ? seasons.data?.[seasonIndex + 1] : undefined;
  const nextEpisodes = useQuery({ ...queries.episodes(seriesId, nextSeason?.id ?? ""), enabled: nextSeason !== undefined });

  if (following) return following;
  return (nextSeason && !nextEpisodes.isPlaceholderData && nextEpisodes.data?.[0]) || null;
}
