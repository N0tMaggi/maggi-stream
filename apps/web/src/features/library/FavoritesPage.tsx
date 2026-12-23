import type { ItemQuery } from "@maggi-stream/core";
import { PageHeader } from "../../ui/PageHeader.tsx";
import { EmptyState } from "../../ui/States.tsx";
import { MediaGrid } from "./MediaGrid.tsx";

const QUERY: ItemQuery = { favorite: true, kinds: ["movie", "series", "episode"], sort: "name" };

export function Component() {
  return (
    <>
      <PageHeader title="Favorites" />
      <MediaGrid query={QUERY} empty={<EmptyState title="No favorites yet" message="Open a title and choose Favorite to find it here again." />} />
    </>
  );
}
