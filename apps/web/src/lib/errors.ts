import { ApiError } from "@maggi-stream/core";

const MESSAGES: Record<ApiError["code"], string> = {
  unauthorized: "Your session has ended. Sign in again.",
  forbidden: "Your account does not have access to this.",
  "not-found": "This title does not exist or was removed.",
  "rate-limited": "Too many requests. Wait a minute and try again.",
  unreachable: "The Jellyfin server does not respond. Check that it is running and try again.",
  unknown: "The server sent an unexpected answer. Try again.",
};

export function errorMessage(error: unknown): string {
  return MESSAGES[error instanceof ApiError ? error.code : "unknown"];
}

const SIGN_IN_MESSAGES: Partial<Record<ApiError["code"], string>> = {
  unauthorized: "Wrong username or password.",
  forbidden: "This account is not allowed to sign in here.",
  "rate-limited": "Too many attempts. Wait a minute and try again.",
};

export function signInErrorMessage(error: unknown): string {
  return (error instanceof ApiError && SIGN_IN_MESSAGES[error.code]) || errorMessage(error);
}
