import { ApiError, type MediaApi } from "@maggi-stream/core";

/** Methods where "unauthorized" does not mean that a running session has ended. */
const OUTSIDE_SESSION: ReadonlySet<PropertyKey> = new Set(["session", "login", "logout"]);

/**
 * Wraps the API so that a rejected session is noticed no matter who made the
 * call: queries, mutations or playback reporting.
 */
export function watchSession(api: MediaApi, onExpired: () => void): MediaApi {
  return new Proxy(api, {
    get(target, name) {
      const member: unknown = Reflect.get(target, name, target);
      if (typeof member !== "function") return member;
      return (...args: unknown[]): unknown => {
        const result: unknown = Reflect.apply(member, target, args);
        if (!(result instanceof Promise) || OUTSIDE_SESSION.has(name)) return result;
        return result.catch((error: unknown) => {
          if (error instanceof ApiError && error.code === "unauthorized") onExpired();
          throw error;
        });
      };
    },
  });
}
