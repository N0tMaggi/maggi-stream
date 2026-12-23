import { ApiError } from "@maggi-stream/core";
import { invoke, type InvokeArgs } from "@tauri-apps/api/core";

const CODES: ReadonlySet<string> = new Set<ApiError["code"]>([
  "unauthorized", "forbidden", "not-found", "rate-limited", "unreachable", "unknown",
]);

export function toApiError(error: unknown): ApiError {
  const { code, message } = (typeof error === "object" && error !== null ? error : {}) as { code?: unknown; message?: unknown };
  return new ApiError(
    typeof code === "string" && CODES.has(code) ? (code as ApiError["code"]) : "unknown",
    typeof message === "string" ? message : "Something went wrong in the app.",
  );
}

/** Calls a command from `src-tauri/src/commands`. Rejects with an `ApiError`. */
export async function call<T = void>(command: string, args?: InvokeArgs): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toApiError(error);
  }
}
