import { ApiError } from "@maggi-stream/core";
import type { Texts } from "../i18n/en.ts";

export function errorMessage(error: unknown, { errors }: Texts): string {
  return errors[error instanceof ApiError ? error.code : "unknown"];
}

export function signInErrorMessage(error: unknown, t: Texts): string {
  switch (error instanceof ApiError && error.code) {
    case "unauthorized":
      return t.signIn.wrongPassword;
    case "forbidden":
      return t.signIn.forbidden;
    case "rate-limited":
      return t.signIn.tooManyAttempts;
    default:
      return errorMessage(error, t);
  }
}
