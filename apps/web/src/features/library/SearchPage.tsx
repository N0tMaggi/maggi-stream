import type { ItemQuery } from "@maggi-stream/core";
import { useSearchParams } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { PageHeader } from "../../ui/PageHeader.tsx";
import { EmptyState } from "../../ui/States.tsx";
import { MediaGrid } from "./MediaGrid.tsx";

export function Component() {
  const { t } = useLocale();
  const [params] = useSearchParams();
  const term = params.get("q")?.trim() ?? "";
  if (!term) {
    return (
      <>
        <PageHeader title={t.search.title} />
        <EmptyState title={t.search.intro} message={t.search.introHint} />
      </>
    );
  }
  const query: ItemQuery = { search: term, kinds: ["movie", "series", "episode"] };
  return (
    <>
      <PageHeader title={t.search.resultsFor(term)} />
      <MediaGrid query={query} empty={<EmptyState title={t.search.nothingFor(term)} message={t.search.nothingHint} />} />
    </>
  );
}
