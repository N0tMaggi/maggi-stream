import { ApiError } from "@maggi-stream/core";
import { QueryClient } from "@tanstack/react-query";

const PERMANENT: ReadonlySet<ApiError["code"]> = new Set(["unauthorized", "forbidden", "not-found", "rate-limited"]);

export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: 60_000,
        retry: (failures, error) => failures < 2 && !(error instanceof ApiError && PERMANENT.has(error.code)),
      },
    },
  });
}
