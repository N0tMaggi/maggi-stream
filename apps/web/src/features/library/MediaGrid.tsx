import type { ItemQuery } from "@maggi-stream/core";
import { useQueries, useQuery } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { errorMessage } from "../../lib/errors.ts";
import { ErrorState, Skeleton } from "../../ui/States.tsx";
import { PosterCard } from "../media/PosterCard.tsx";
import { useMediaQueries } from "../media/queries.ts";
import { useGridWindow } from "./useGridWindow.ts";

const PAGE_SIZE = 60;

const pageOf = (query: ItemQuery, page: number): ItemQuery => ({ ...query, offset: page * PAGE_SIZE, limit: PAGE_SIZE });

/** Number of titles for a query. Shares its request with the grid. */
export function useItemCount(query: ItemQuery): number | undefined {
  return useQuery(useMediaQueries().items(pageOf(query, 0))).data?.total;
}

/**
 * Poster grid for any number of titles. Only rows near the screen are rendered,
 * and only the pages they belong to are requested.
 */
export function MediaGrid({ query, empty }: { query: ItemQuery; empty: ReactNode }) {
  const { t } = useLocale();
  const queries = useMediaQueries();
  const { container, columns, rowHeight, gapX, gapY, firstRow, lastRow } = useGridWindow();
  const first = useQuery(queries.items(pageOf(query, 0)));
  const total = first.data?.total ?? columns * 4;

  const start = Math.min(firstRow * columns, total);
  const end = Math.min((lastRow + 1) * columns, total);
  const firstPage = Math.floor(start / PAGE_SIZE);
  const lastPage = Math.floor(Math.max(start, end - 1) / PAGE_SIZE);
  const pages = useQueries({
    queries: Array.from({ length: lastPage - firstPage + 1 }, (_, index) => queries.items(pageOf(query, firstPage + index))),
  });

  const failed = first.isError ? first : pages.find((page) => page.isError);
  if (failed) {
    return (
      <ErrorState
        title={t.library.titlesFailed}
        message={errorMessage(failed.error, t)}
        onRetry={() => Promise.all([first.refetch(), ...pages.filter((page) => page.isError).map((page) => page.refetch())])}
      />
    );
  }
  if (first.data?.total === 0) return empty;

  const cells = Array.from({ length: end - start }, (_, index) => {
    const position = start + index;
    const item = pages[Math.floor(position / PAGE_SIZE) - firstPage]?.data?.items[position % PAGE_SIZE];
    return (
      <li key={position} aria-setsize={total} aria-posinset={position + 1} className="min-w-0">
        {item ? <PosterCard item={item} /> : <Skeleton className="aspect-2/3" />}
      </li>
    );
  });

  return (
    <div ref={container} aria-busy={first.isPending} style={{ height: Math.ceil(total / columns) * rowHeight }}>
      <ul
        className="grid"
        style={{
          transform: `translateY(${Math.floor(start / columns) * rowHeight}px)`,
          gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
          gridAutoRows: rowHeight - gapY,
          columnGap: gapX,
          rowGap: gapY,
        }}
      >
        {cells}
      </ul>
    </div>
  );
}
