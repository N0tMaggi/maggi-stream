import { useQuery } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { Navigate, Outlet, useLocation } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { errorMessage } from "../../lib/errors.ts";
import { useApi } from "../../platform/platform.ts";
import { ErrorState } from "../../ui/States.tsx";
import { sessionQuery } from "./session.ts";

/** `children` stay the same on all pages behind the sign-in. */
export function RequireSession({ children }: { children?: ReactNode }) {
  const { t } = useLocale();
  const session = useQuery(sessionQuery(useApi()));
  const location = useLocation();

  if (session.isPending) return <div role="status" aria-label={t.common.loading} className="min-h-dvh" />;
  if (session.isError) {
    return (
      <div className="grid min-h-dvh place-items-center p-6">
        <ErrorState title={t.signIn.sessionCheckFailed} message={errorMessage(session.error, t)} onRetry={session.refetch} />
      </div>
    );
  }
  if (!session.data) {
    const next = location.pathname + location.search;
    return <Navigate to={next === "/" ? "/sign-in" : `/sign-in?next=${encodeURIComponent(next)}`} replace />;
  }
  return <><Outlet />{children}</>;
}
