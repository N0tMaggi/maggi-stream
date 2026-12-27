import type { MediaItem } from "@maggi-stream/core";
import { useQuery } from "@tanstack/react-query";
import { Check, HardDrive, Play } from "lucide-react";
import { Link, useSearchParams } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { errorMessage } from "../../lib/errors.ts";
import { usePlatform, type PreloadedFilm } from "../../platform/platform.ts";
import { Select } from "../../ui/Select.tsx";
import { EmptyState, ErrorState, Skeleton } from "../../ui/States.tsx";
import { MediaImage } from "../media/MediaImage.tsx";
import { itemPath, playPath } from "../media/links.ts";
import { ProgressLine } from "../media/ProgressLine.tsx";
import { useMediaQueries } from "../media/queries.ts";
import { SeasonButton } from "../preload/SeasonButton.tsx";
import { usePreloadStatus } from "../preload/usePreload.ts";

export function Seasons({ seriesId }: { seriesId: string }) {
  const { t } = useLocale();
  const queries = useMediaQueries();
  const { preload } = usePlatform();
  const preloaded = usePreloadStatus(preload);
  const [params, setParams] = useSearchParams();
  const seasons = useQuery(queries.seasons(seriesId));
  const season = seasons.data?.find((candidate) => candidate.id === params.get("season")) ?? seasons.data?.[0];
  const episodes = useQuery({ ...queries.episodes(seriesId, season?.id ?? ""), enabled: season !== undefined });

  const failed = seasons.isError ? seasons : episodes.isError ? episodes : null;
  return (
    <section aria-labelledby="episodes-heading">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <h2 id="episodes-heading" className="text-lg font-semibold tracking-tight">{t.detail.episodes}</h2>
        {season && (
          <div className="flex flex-wrap items-center gap-2">
            {preload && <SeasonButton preload={preload} status={preloaded} seriesId={seriesId} seasonId={season.id} />}
            <Select
              label={t.detail.season}
              value={season.id}
              options={(seasons.data ?? []).map(({ id, title }) => ({ value: id, label: title }))}
              onChange={(id) => setParams({ season: id }, { replace: true, preventScrollReset: true })}
            />
          </div>
        )}
      </div>
      {failed && <ErrorState title={t.detail.episodesFailed} message={errorMessage(failed.error, t)} onRetry={failed.refetch} />}
      {!failed && seasons.data?.length === 0 && <EmptyState title={t.detail.noEpisodes} message={t.detail.noEpisodesHint} />}
      {!failed && seasons.data?.length !== 0 && (
        <ul className="divide-y divide-line overflow-hidden rounded-xl border border-line bg-surface">
          {episodes.data
            ? episodes.data.map((episode) => (
              <EpisodeRow key={episode.id} episode={episode} film={preloaded.films.find(({ itemId }) => itemId === episode.id)} />
            ))
            : Array.from({ length: 4 }, (_, index) => <li key={index} className="p-3"><Skeleton className="h-20 bg-raised" /></li>)}
        </ul>
      )}
    </section>
  );
}

function EpisodeRow({ episode, film }: { episode: MediaItem; film: PreloadedFilm | undefined }) {
  const { t, format } = useLocale();
  return (
    <li className="flex items-center gap-4 p-3">
      <Link to={playPath(episode.id)} aria-label={t.media.playEpisode(episode.episodeNumber, episode.title)} className="group relative w-32 shrink-0 overflow-hidden rounded-lg sm:w-40">
        <MediaImage item={episode} kinds={["thumb", "poster"]} width={320} className="aspect-video w-full" />
        <span className="absolute bottom-1.5 left-1.5 grid size-7 place-items-center rounded-full bg-bg/85 group-hover:bg-accent group-hover:text-on-accent">
          <Play aria-hidden className="size-3 fill-current" />
        </span>
      </Link>
      <div className="min-w-0 flex-1">
        <Link to={itemPath(episode)} className="block truncate rounded text-sm font-medium hover:underline">
          {episode.episodeNumber !== null && <span className="mr-2 text-muted tabular-nums">{episode.episodeNumber}</span>}
          {episode.title}
        </Link>
        {episode.overview && <p className="mt-1 line-clamp-2 max-w-prose text-xs text-muted max-sm:hidden">{episode.overview}</p>}
        <p className="mt-1 flex items-center gap-3 text-xs text-muted">
          {episode.runtimeSeconds && format.runtime(episode.runtimeSeconds)}
          {episode.played && <span className="flex items-center gap-1"><Check aria-hidden className="size-3" />{t.media.played}</span>}
          {film && (
            <span className="flex items-center gap-1 tabular-nums">
              <HardDrive aria-hidden className="size-3" />{film.done ? t.preload.onThisPc : t.preload.loading(format.percent(film.percent / 100))}
            </span>
          )}
        </p>
        {episode.progress > 0 && <div className="mt-2 max-w-40"><ProgressLine value={episode.progress} /></div>}
      </div>
    </li>
  );
}
