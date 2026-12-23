import type { ItemQuery } from "@maggi-stream/core";
import { useSearchParams } from "react-router";
import { PageHeader } from "../../ui/PageHeader.tsx";
import { EmptyState } from "../../ui/States.tsx";
import { MediaGrid } from "./MediaGrid.tsx";

export function Component() {
  const [params] = useSearchParams();
  const term = params.get("q")?.trim() ?? "";
  if (!term) {
    return (
      <>
        <PageHeader title="Search" />
        <EmptyState title="Search your libraries" message="Type a movie, series or episode title in the field above." />
      </>
    );
  }
  const query: ItemQuery = { search: term, kinds: ["movie", "series", "episode"] };
  return (
    <>
      <PageHeader title={`Results for "${term}"`} />
      <MediaGrid query={query} empty={<EmptyState title={`Nothing found for "${term}"`} message="Check the spelling or try a shorter word." />} />
    </>
  );
}
