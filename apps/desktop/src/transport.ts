import type { Query, RequestOptions, Transport } from "@maggi-stream/core";
import { call } from "./ipc.ts";

/** Answered in Rust, which adds the access token. Has to match `media_protocol.rs`. */
const MEDIA_ORIGIN = "http://media.localhost";

type SessionUser = NonNullable<Awaited<ReturnType<Transport["session"]>>>;

function toStrings(query: Query = {}): Record<string, string> {
  return Object.fromEntries(
    Object.entries(query).flatMap(([name, value]) => (value === undefined ? [] : [[name, String(value)]])),
  );
}

/** Sends every request through Rust, which holds the access token. */
export class TauriTransport implements Transport {
  // `keepalive` needs no support: Rust finishes a request even if the page is gone.
  async request<T>(method: "GET" | "POST" | "DELETE", path: string, { query, body }: RequestOptions = {}): Promise<T> {
    const answer = await call<T | null>("jellyfin_request", { method, path, query: toStrings(query), body });
    return (answer ?? undefined) as T;
  }

  url(path: string, query?: Query): string {
    const search = new URLSearchParams(toStrings(query)).toString();
    return `${MEDIA_ORIGIN}${path}${search && `?${search}`}`;
  }

  session(): Promise<SessionUser | null> {
    return call("session");
  }

  login(username: string, password: string): Promise<SessionUser> {
    return call("sign_in", { username, password });
  }

  logout(): Promise<void> {
    return call("sign_out");
  }
}
