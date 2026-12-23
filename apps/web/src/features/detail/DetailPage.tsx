import type { MediaItemDetails } from "@maggi-stream/core";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link, useParams } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { errorMessage } from "../../lib/errors.ts";
import { episodeCode } from "../../lib/format.ts";
import { ErrorState, Skeleton } from "../../ui/States.tsx";
import { FavoriteButton, PlayedButton } from "../media/FlagButtons.tsx";
import { MediaImage } from "../media/MediaImage.tsx";
import { MediaRow } from "../media/MediaRow.tsx";
import { PosterCard } from "../media/PosterCard.tsx";
import { useMediaQueries } from "../media/queries.ts";
import { People } from "./People.tsx";
import { PlayButtons, SeriesPlayButton } from "./PlayButtons.tsx";
import { Seasons } from "./Seasons.tsx";
import { VersionInfo } from "./VersionInfo.tsx";

export function Component() {
  const { t } = useLocale();
  const { id = "" } = useParams();
  const details = useQuery(useMediaQueries().item(id));

  if (details.isPending) return <DetailSkeleton />;
  if (details.isError) {
    return <ErrorState title={t.detail.failed} message={errorMessage(details.error, t)} onRetry={details.refetch} />;
  }
  return <Details key={id} item={details.data} />;
}

function Details({ item }: { item: MediaItemDetails }) {
  const { t, format } = useLocale();
  const [versionId, setVersionId] = useState(item.versions[0]?.id);
  const version = item.versions.find((candidate) => candidate.id === versionId) ?? item.versions[0];
  const facts = [
    item.year,
    item.runtimeSeconds && item.kind !== "series" ? format.runtime(item.runtimeSeconds) : null,
    item.officialRating,
    item.communityRating !== null ? t.common.of(format.rating(item.communityRating), "10") : null,
  ].filter((fact) => fact !== null);

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-10">
      <title>{`${item.title} - maggi-stream`}</title>
      <div>
        {(item.images.backdrop ?? item.images.thumb) && (
          <MediaImage item={item} kinds={["backdrop", "thumb"]} width={1600} eager className="h-44 w-full rounded-xl border border-line sm:h-72 xl:h-80" />
        )}
        <div className="flex gap-8 md:px-8">
          <MediaImage
            item={item}
            kinds={["poster"]}
            width={480}
            eager
            className="relative -mt-24 aspect-2/3 w-52 shrink-0 self-start rounded-lg border border-border max-md:hidden"
          />
          <div className="grid min-w-0 flex-1 content-start gap-4 pt-6">
            <div>
              {item.kind === "episode" && item.seriesId && (
                <p className="mb-1 text-sm text-muted">
                  <Link to={`/item/${encodeURIComponent(item.seriesId)}`} className="rounded font-medium text-accent hover:underline">{item.seriesTitle}</Link>
                  {` ${episodeCode(item, t)}`}
                </p>
              )}
              <h1 className="text-3xl font-semibold tracking-tight text-balance">{item.title}</h1>
              <ul className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-sm text-muted">
                {facts.map((fact) => <li key={fact}>{fact}</li>)}
              </ul>
            </div>
            <div className="flex flex-wrap gap-2">
              {item.kind === "series" ? <SeriesPlayButton series={item} /> : version && <PlayButtons item={item} versionId={version.id} />}
              <FavoriteButton item={item} />
              <PlayedButton item={item} />
            </div>
            {item.tagline && <p className="font-medium">{item.tagline}</p>}
            {item.overview && <p className="max-w-prose text-sm leading-relaxed">{item.overview}</p>}
            {item.genres.length > 0 && <p className="text-sm text-muted">{item.genres.join(", ")}</p>}
          </div>
        </div>
      </div>
      {item.kind === "series" && <Seasons seriesId={item.id} />}
      {version && <VersionInfo versions={item.versions} selected={version} onSelect={setVersionId} />}
      {item.people.length > 0 && <People people={item.people} />}
      <Similar id={item.id} />
    </div>
  );
}

function Similar({ id }: { id: string }) {
  const { t } = useLocale();
  const similar = useQuery(useMediaQueries().similar(id));
  if (!similar.data?.length) return null;
  return (
    <MediaRow title={t.detail.similar} shape="poster">
      {similar.data.map((item) => <PosterCard key={item.id} item={item} />)}
    </MediaRow>
  );
}

function DetailSkeleton() {
  const { t } = useLocale();
  return (
    <div role="status" aria-label={t.common.loading}>
      <Skeleton className="h-44 sm:h-72 xl:h-80" />
      <Skeleton className="mt-6 h-9 w-72 max-w-full" />
      <Skeleton className="mt-4 h-9 w-56" />
      <Skeleton className="mt-4 h-24 max-w-prose" />
    </div>
  );
}
