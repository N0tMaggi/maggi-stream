import type { MediaItem } from "@maggi-stream/core";
import { useQuery } from "@tanstack/react-query";
import { Play, RotateCcw } from "lucide-react";
import { episodeCode, formatTime } from "../../lib/format.ts";
import { ButtonLink } from "../../ui/Button.tsx";
import { playPath } from "../media/links.ts";
import { useMediaQueries } from "../media/queries.ts";

export function PlayButtons({ item, versionId }: { item: MediaItem; versionId: string }) {
  if (item.positionSeconds <= 0) {
    return <ButtonLink to={playPath(item.id, { versionId })} variant="primary"><Play className="fill-current" />Play</ButtonLink>;
  }
  return (
    <>
      <ButtonLink to={playPath(item.id, { versionId })} variant="primary">
        <Play className="fill-current" />
        {`Resume at ${formatTime(item.positionSeconds)}`}
      </ButtonLink>
      <ButtonLink to={playPath(item.id, { versionId, fromStart: true })}><RotateCcw />Start over</ButtonLink>
    </>
  );
}

/** Plays the first episode that has not been finished. */
export function SeriesPlayButton({ series }: { series: MediaItem }) {
  const queries = useMediaQueries();
  const seasons = useQuery(queries.seasons(series.id));
  const season = seasons.data?.find((candidate) => !candidate.played && candidate.seasonNumber !== 0) ?? seasons.data?.[0];
  const episodes = useQuery({ ...queries.episodes(series.id, season?.id ?? ""), enabled: season !== undefined });
  const episode = episodes.data?.find((candidate) => !candidate.played) ?? episodes.data?.[0];
  if (!episode) return null;
  return (
    <ButtonLink to={playPath(episode.id)} variant="primary">
      <Play className="fill-current" />
      {`${episode.positionSeconds > 0 ? "Resume" : "Play"} ${episodeCode(episode)}`}
    </ButtonLink>
  );
}
