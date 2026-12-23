import { useLocale } from "../../i18n/locale.ts";
import { ButtonLink } from "../../ui/Button.tsx";
import { EmptyState, ErrorState } from "../../ui/States.tsx";

export function NotFoundPage() {
  const { t } = useLocale();
  return (
    <>
      <title>{`${t.errorPages.notFound} - maggi-stream`}</title>
      <EmptyState
        title={t.errorPages.notFound}
        message={t.errorPages.notFoundHint}
        action={<ButtonLink to="/">{t.common.goHome}</ButtonLink>}
      />
    </>
  );
}

/** Shown when a page crashes or its code cannot be loaded, for example after an update. */
export function RouteErrorPage() {
  const { t } = useLocale();
  return (
    <div className="grid min-h-dvh place-items-center p-6">
      <ErrorState
        title={t.errorPages.crashed}
        message={t.errorPages.crashedHint}
        onRetry={() => location.reload()}
      />
    </div>
  );
}
