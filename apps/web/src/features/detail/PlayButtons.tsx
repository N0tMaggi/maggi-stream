import type { MediaItem } from "@maggi-stream/core";
import { useQuery } from "@tanstack/react-query";
import { Play, RotateCcw } from "lucide-react";
import { useLocale } from "../../i18n/locale.ts";
import { episodeCode, formatTime } from "../../lib/format.ts";
import { ButtonLink } from "../../ui/Button.tsx";
import { playPath } from "../media/links.ts";
import { useMediaQueries } from "../media/queries.ts";

export function PlayButtons({ item, versionId }: { item: MediaItem; versionId: string }) {
  const { t } = useLocale();
  if (item.positionSeconds <= 0) {
    return <ButtonLink to={playPath(item.id, { versionId })} variant="primary"><Play className="fill-current" />{t.media.play}</ButtonLink>;
  }
  return (
    <>
      <ButtonLink to={playPath(item.id, { versionId })} variant="primary">
        <Play className="fill-current" />
        {t.media.resumeAt(formatTime(item.positionSeconds))}
      </ButtonLink>
      <ButtonLink to={playPath(item.id, { versionId, fromStart: true })}><RotateCcw />{t.media.startOver}</ButtonLink>
    </>
  );
}

/** Plays the first episode that has not been finished. */
export function SeriesPlayButton({ series }: { series: MediaItem }) {
  const { t } = useLocale();
  const queries = useMediaQueries();
  const seasons = useQuery(queries.seasons(series.id));
  const season = seasons.data?.find((candidate) => !candidate.played && candidate.seasonNumber !== 0) ?? seasons.data?.[0];
  const episodes = useQuery({ ...queries.episodes(series.id, season?.id ?? ""), enabled: season !== undefined });
  const episode = episodes.data?.find((candidate) => !candidate.played) ?? episodes.data?.[0];
  if (!episode) return null;
  const code = episodeCode(episode, t);
  return (
    <ButtonLink to={playPath(episode.id)} variant="primary">
      <Play className="fill-current" />
      {episode.positionSeconds > 0 ? t.media.resumeTitle(code) : t.media.playTitle(code)}
    </ButtonLink>
  );
}
