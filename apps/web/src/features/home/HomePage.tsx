import type { Library } from "@maggi-stream/core";
import { useQuery } from "@tanstack/react-query";
import { useLocale } from "../../i18n/locale.ts";
import { errorMessage } from "../../lib/errors.ts";
import { EmptyState, ErrorState, Skeleton } from "../../ui/States.tsx";
import { MediaRow } from "../media/MediaRow.tsx";
import { PosterCard } from "../media/PosterCard.tsx";
import { useLibraries, useMediaQueries } from "../media/queries.ts";
import { WideCard } from "../media/WideCard.tsx";
import { ContinueLead } from "./ContinueLead.tsx";

export function HomePage() {
  const { t } = useLocale();
  const queries = useMediaQueries();
  const resume = useQuery(queries.resume());
  const nextUp = useQuery(queries.nextUp());
  const libraries = useLibraries();

  const failed = [libraries, resume, nextUp].find((query) => query.isError);
  if (failed) {
    return (
      <ErrorState
        title={t.home.failed}
        message={errorMessage(failed.error, t)}
        onRetry={() => Promise.all([libraries.refetch(), resume.refetch(), nextUp.refetch()])}
      />
    );
  }

  // Episodes that are already being watched would otherwise appear twice.
  const [lead, ...others] = resume.data ?? [];
  const upcoming = nextUp.data?.filter((item) => !resume.data?.some(({ id }) => id === item.id));

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-10">
      <title>{`${t.shell.home} - maggi-stream`}</title>
      <h1 className="sr-only">{t.shell.home}</h1>
      {resume.isPending && <Skeleton className="h-64" />}
      {lead && <ContinueLead item={lead} />}
      {others.length > 0 && (
        <MediaRow title={t.home.continueWatching} shape="wide">
          {others.map((item) => <WideCard key={item.id} item={item} />)}
        </MediaRow>
      )}
      {(nextUp.isPending || (upcoming && upcoming.length > 0)) && (
        <MediaRow title={t.home.nextUp} shape="wide" loading={nextUp.isPending}>
          {upcoming?.map((item) => <WideCard key={item.id} item={item} />)}
        </MediaRow>
      )}
      {libraries.data?.map((library) => <LatestRow key={library.id} library={library} />)}
      {libraries.data?.length === 0 && (
        <EmptyState title={t.home.noLibraries} message={t.home.noLibrariesHint} />
      )}
    </div>
  );
}

function LatestRow({ library }: { library: Library }) {
  const { t } = useLocale();
  const latest = useQuery(useMediaQueries().latest(library.id));
  if (latest.isError || latest.data?.length === 0) return null;
  return (
    <MediaRow title={t.home.latestIn(library.name)} to={`/library/${encodeURIComponent(library.id)}`} shape="poster" loading={latest.isPending}>
      {latest.data?.map((item) => <PosterCard key={item.id} item={item} />)}
    </MediaRow>
  );
}
