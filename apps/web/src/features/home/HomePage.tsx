import type { Library } from "@maggi-stream/core";
import { useQuery } from "@tanstack/react-query";
import { errorMessage } from "../../lib/errors.ts";
import { EmptyState, ErrorState, Skeleton } from "../../ui/States.tsx";
import { MediaRow } from "../media/MediaRow.tsx";
import { PosterCard } from "../media/PosterCard.tsx";
import { useLibraries, useMediaQueries } from "../media/queries.ts";
import { WideCard } from "../media/WideCard.tsx";
import { ContinueLead } from "./ContinueLead.tsx";

export function HomePage() {
  const queries = useMediaQueries();
  const resume = useQuery(queries.resume());
  const nextUp = useQuery(queries.nextUp());
  const libraries = useLibraries();

  const failed = [libraries, resume, nextUp].find((query) => query.isError);
  if (failed) {
    return (
      <ErrorState
        title="Home could not be loaded"
        message={errorMessage(failed.error)}
        onRetry={() => Promise.all([libraries.refetch(), resume.refetch(), nextUp.refetch()])}
      />
    );
  }

  // Episodes that are already being watched would otherwise appear twice.
  const [lead, ...others] = resume.data ?? [];
  const upcoming = nextUp.data?.filter((item) => !resume.data?.some(({ id }) => id === item.id));

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-10">
      <title>Home - maggi-stream</title>
      <h1 className="sr-only">Home</h1>
      {resume.isPending && <Skeleton className="h-64" />}
      {lead && <ContinueLead item={lead} />}
      {others.length > 0 && (
        <MediaRow title="Continue watching" shape="wide">
          {others.map((item) => <WideCard key={item.id} item={item} />)}
        </MediaRow>
      )}
      {(nextUp.isPending || (upcoming && upcoming.length > 0)) && (
        <MediaRow title="Next up" shape="wide" loading={nextUp.isPending}>
          {upcoming?.map((item) => <WideCard key={item.id} item={item} />)}
        </MediaRow>
      )}
      {libraries.data?.map((library) => <LatestRow key={library.id} library={library} />)}
      {libraries.data?.length === 0 && (
        <EmptyState title="No libraries yet" message="Your account cannot see any library. Ask the person who runs the server for access." />
      )}
    </div>
  );
}

function LatestRow({ library }: { library: Library }) {
  const latest = useQuery(useMediaQueries().latest(library.id));
  if (latest.isError || latest.data?.length === 0) return null;
  return (
    <MediaRow title={`Latest in ${library.name}`} to={`/library/${encodeURIComponent(library.id)}`} shape="poster" loading={latest.isPending}>
      {latest.data?.map((item) => <PosterCard key={item.id} item={item} />)}
    </MediaRow>
  );
}
