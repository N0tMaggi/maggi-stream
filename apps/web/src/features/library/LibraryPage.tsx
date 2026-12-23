import type { ItemKind, ItemQuery, Library } from "@maggi-stream/core";
import { useQuery } from "@tanstack/react-query";
import { clsx } from "clsx";
import { useParams } from "react-router";
import { errorMessage } from "../../lib/errors.ts";
import { Button } from "../../ui/Button.tsx";
import { PageHeader } from "../../ui/PageHeader.tsx";
import { Select } from "../../ui/Select.tsx";
import { EmptyState, ErrorState } from "../../ui/States.tsx";
import { useLibraries, useMediaQueries } from "../media/queries.ts";
import { filterQuery, SORT_OPTIONS, useFilters } from "./filters.ts";
import { MediaGrid, useItemCount } from "./MediaGrid.tsx";

const KINDS: Partial<Record<Library["kind"], ItemKind[]>> = { movies: ["movie"], series: ["series"] };

/** A library, or a collection or folder inside one. */
export function Component() {
  const { id = "" } = useParams();
  const queries = useMediaQueries();
  const libraries = useLibraries();
  const library = libraries.data?.find((candidate) => candidate.id === id);
  const folder = useQuery({ ...queries.item(id), enabled: libraries.isSuccess && !library });
  const genres = useQuery(queries.genres(id));
  const { filters, active, change, clear } = useFilters();

  const kinds = library && KINDS[library.kind];
  const query: ItemQuery = { libraryId: id, ...(kinds && { kinds }), ...filterQuery(filters) };
  if (libraries.isPending) return null;
  const failed = [libraries, folder].find((query) => query.isError);
  if (failed) {
    return <ErrorState title="This library could not be opened" message={errorMessage(failed.error)} onRetry={failed.refetch} />;
  }

  return (
    <>
      <PageHeader title={library?.name ?? folder.data?.title ?? "Library"}>
        <TitleCount query={query} />
      </PageHeader>
      <div className="mb-6 flex flex-wrap gap-2">
        <Select label="Sort by" value={filters.sort} options={SORT_OPTIONS} onChange={(sort) => change({ sort })} />
        <Select
          label="Genre"
          value={filters.genre}
          options={[{ value: "", label: "All genres" }, ...(genres.data ?? []).map((genre) => ({ value: genre, label: genre }))]}
          onChange={(genre) => change({ genre })}
          className="max-w-48"
        />
        <FilterButton label="Unplayed" active={filters.unplayed} onToggle={() => change({ unplayed: !filters.unplayed })} />
        <FilterButton label="Favorites" active={filters.favorite} onToggle={() => change({ favorite: !filters.favorite })} />
        {active && <Button variant="ghost" onClick={clear}>Clear filters</Button>}
      </div>
      <MediaGrid
        query={query}
        empty={
          active ? (
            <EmptyState title="Nothing matches these filters" message="Remove a filter to see more titles." action={<Button onClick={clear}>Clear filters</Button>} />
          ) : (
            <EmptyState title="Nothing here yet" message="Titles appear here once Jellyfin has scanned them." />
          )
        }
      />
    </>
  );
}

function TitleCount({ query }: { query: ItemQuery }) {
  const count = useItemCount(query);
  if (count === undefined) return null;
  return <p className="text-sm text-muted tabular-nums">{`${count.toLocaleString("en")} ${count === 1 ? "title" : "titles"}`}</p>;
}

function FilterButton({ label, active, onToggle }: { label: string; active: boolean; onToggle(): void }) {
  return (
    <Button aria-pressed={active} onClick={onToggle} className={clsx(active && "border-accent! text-accent")}>
      {label}
    </Button>
  );
}
