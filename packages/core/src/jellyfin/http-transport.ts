import { ApiError } from "../media.ts";
import type { Query, RequestOptions, Transport } from "../transport.ts";

type SessionUser = NonNullable<Awaited<ReturnType<Transport["session"]>>>;

const CODE_BY_STATUS: Readonly<Record<number, ApiError["code"]>> = {
  401: "unauthorized", 403: "forbidden", 404: "not-found", 429: "rate-limited", 502: "unreachable", 504: "unreachable",
};
const CODES: ReadonlySet<string> = new Set<ApiError["code"]>([
  "unauthorized", "forbidden", "not-found", "rate-limited", "unreachable", "unknown",
]);

function toSearch(query: Query = {}): string {
  const parameters = new URLSearchParams();
  for (const [name, value] of Object.entries(query)) {
    if (value !== undefined) parameters.set(name, String(value));
  }
  const search = parameters.toString();
  return search && `?${search}`;
}

async function toApiError(response: Response): Promise<ApiError> {
  const body = (await response.json().catch(() => null)) as { error?: { code?: string; message?: string } } | null;
  const code = body?.error?.code;
  return new ApiError(
    code && CODES.has(code) ? (code as ApiError["code"]) : (CODE_BY_STATUS[response.status] ?? "unknown"),
    body?.error?.message ?? `The server answered with status ${response.status}.`,
  );
}

/** Talks to `apps/server` on the same origin. The session lives in an `HttpOnly` cookie. */
export class HttpTransport implements Transport {
  request<T>(method: "GET" | "POST" | "DELETE", path: string, options: RequestOptions = {}): Promise<T> {
    return this.#fetch<T>(method, this.url(path, options.query), options);
  }

  url(path: string, query?: Query): string {
    return `/api/jf${path}${toSearch(query)}`;
  }

  async session(): Promise<SessionUser | null> {
    return (await this.#fetch<{ user: SessionUser | null }>("GET", "/api/session")).user;
  }

  async login(username: string, password: string): Promise<SessionUser> {
    return (await this.#fetch<{ user: SessionUser }>("POST", "/api/session", { body: { username, password } })).user;
  }

  logout(): Promise<void> {
    return this.#fetch("DELETE", "/api/session");
  }

  async #fetch<T>(method: string, url: string, { body, keepalive = false }: RequestOptions = {}): Promise<T> {
    let response: Response;
    try {
      response = await fetch(url, {
        method,
        keepalive,
        ...(body !== undefined && { body: JSON.stringify(body), headers: { "Content-Type": "application/json" } }),
      });
    } catch {
      throw new ApiError("unreachable", "The server does not respond.");
    }
    if (!response.ok) throw await toApiError(response);
    // Actions such as playback reports answer without a body.
    const text = await response.text();
    return (text ? JSON.parse(text) : undefined) as T;
  }
}
