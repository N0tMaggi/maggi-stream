import type { MediaItem } from "@maggi-stream/core";
import { useQuery } from "@tanstack/react-query";
import { useMediaQueries } from "../media/queries.ts";

/** The episode after (1) or before (-1) this one, also across the ends of a season. */
export function useEpisodeBeside(item: MediaItem, step: 1 | -1): MediaItem | null {
  const queries = useMediaQueries();
  const seriesId = item.seriesId ?? "";
  const seasonId = item.seasonId ?? "";
  const isEpisode = item.kind === "episode" && seriesId !== "" && seasonId !== "";

  const episodes = useQuery({ ...queries.episodes(seriesId, seasonId), enabled: isEpisode });
  const index = episodes.data?.findIndex(({ id }) => id === item.id) ?? -1;
  const beside = index >= 0 ? episodes.data?.[index + step] : undefined;
  const isOutermost = index >= 0 && !beside;

  const seasons = useQuery({ ...queries.seasons(seriesId), enabled: isEpisode && isOutermost });
  const seasonIndex = seasons.data?.findIndex(({ id }) => id === seasonId) ?? -1;
  const season = seasonIndex >= 0 ? seasons.data?.[seasonIndex + step] : undefined;
  const others = useQuery({ ...queries.episodes(seriesId, season?.id ?? ""), enabled: season !== undefined });

  if (beside) return beside;
  return (season && !others.isPlaceholderData && others.data?.at(step === 1 ? 0 : -1)) || null;
}
