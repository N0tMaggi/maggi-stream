import { useQuery } from "@tanstack/react-query";
import { Navigate, Outlet, useLocation } from "react-router";
import { errorMessage } from "../../lib/errors.ts";
import { useApi } from "../../platform/platform.ts";
import { ErrorState } from "../../ui/States.tsx";
import { sessionQuery } from "./session.ts";

export function RequireSession() {
  const session = useQuery(sessionQuery(useApi()));
  const location = useLocation();

  if (session.isPending) return <div role="status" aria-label="Loading" className="min-h-dvh" />;
  if (session.isError) {
    return (
      <div className="grid min-h-dvh place-items-center p-6">
        <ErrorState title="Could not check your session" message={errorMessage(session.error)} onRetry={session.refetch} />
      </div>
    );
  }
  if (!session.data) {
    const next = location.pathname + location.search;
    return <Navigate to={next === "/" ? "/sign-in" : `/sign-in?next=${encodeURIComponent(next)}`} replace />;
  }
  return <Outlet />;
}
