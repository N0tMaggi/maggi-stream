import { queryOptions, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { MediaApi, User } from "@maggi-stream/core";
import { useApi, usePlatform } from "../../platform/platform.ts";

export const sessionKey = ["session"] as const;

export const sessionQuery = (api: MediaApi) =>
  queryOptions({ queryKey: sessionKey, queryFn: () => api.session(), staleTime: Infinity });

/** The signed-in user. Only for components below `RequireSession`. */
export function useUser(): User {
  const { data } = useQuery(sessionQuery(useApi()));
  if (!data) throw new Error("No session");
  return data;
}

export function useConfig() {
  const platform = usePlatform();
  return useQuery({ queryKey: ["config"], queryFn: () => platform.config(), staleTime: Infinity });
}

export function useSignOut() {
  const api = useApi();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => api.logout(),
    onSuccess: () => queryClient.setQueryData(sessionKey, null),
  });
}

/** Only paths inside this app, so that `?next=` cannot lead to another site. */
export function safeReturnPath(next: string | null): string {
  if (!next) return "/";
  const base = "http://app.invalid";
  const url = URL.canParse(next, base) ? new URL(next, base) : null;
  if (!url || url.origin !== base || !next.startsWith("/") || url.pathname === "/sign-in") return "/";
  return url.pathname + url.search;
}
