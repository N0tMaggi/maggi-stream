import { ButtonLink } from "../../ui/Button.tsx";
import { EmptyState, ErrorState } from "../../ui/States.tsx";

export function NotFoundPage() {
  return (
    <>
      <title>Page not found - maggi-stream</title>
      <EmptyState
        title="Page not found"
        message="This address does not exist. Check it or go back to the start."
        action={<ButtonLink to="/">Go to home</ButtonLink>}
      />
    </>
  );
}

/** Shown when a page crashes or its code cannot be loaded, for example after an update. */
export function RouteErrorPage() {
  return (
    <div className="grid min-h-dvh place-items-center p-6">
      <ErrorState
        title="This page could not be opened"
        message="Reload to get the current version. If that does not help, the server may be offline."
        onRetry={() => location.reload()}
      />
    </div>
  );
}
