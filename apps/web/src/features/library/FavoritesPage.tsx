import type { ItemQuery } from "@maggi-stream/core";
import { useLocale } from "../../i18n/locale.ts";
import { PageHeader } from "../../ui/PageHeader.tsx";
import { EmptyState } from "../../ui/States.tsx";
import { MediaGrid } from "./MediaGrid.tsx";

const QUERY: ItemQuery = { favorite: true, kinds: ["movie", "series", "episode"], sort: "name" };

export function Component() {
  const { t } = useLocale();
  return (
    <>
      <PageHeader title={t.library.favorites} />
      <MediaGrid query={QUERY} empty={<EmptyState title={t.library.noFavorites} message={t.library.noFavoritesHint} />} />
    </>
  );
}
