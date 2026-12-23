import type { IncomingHttpHeaders, IncomingMessage, OutgoingHttpHeaders, ServerResponse } from "node:http";
import { pipeline } from "node:stream/promises";
import { rateLimitKey } from "../client-ip.ts";
import { HttpError, readBody } from "../http.ts";
import { readText } from "../jellyfin.ts";
import type { JellyfinClient } from "../jellyfin.ts";
import type { RateLimiter } from "../rate-limit.ts";
import { PROXY_CONTENT_SECURITY_POLICY } from "../security-headers.ts";
import type { SessionStore } from "../session/session-store.ts";
import type { AccessChecker } from "./access.ts";
import { matchRoute } from "./allowlist.ts";
import type { RouteKind } from "./allowlist.ts";
import { cleanQuery, stripCredentials, stripCredentialsFromJson } from "./credentials.ts";

const MAX_BODY_BYTES = 256 * 1024;
/** Starting a conversion can take Jellyfin a while. */
const MEDIA_TIMEOUT_MS = 120_000;
/** Jellyfin answers only after the subtitle provider has. */
const PROVIDER_TIMEOUT_MS = 45_000;
/** A paused player stops reading, which must not end the download right away. */
const MEDIA_IDLE_TIMEOUT_MS = 15 * 60_000;

const REQUEST_HEADERS = ["accept", "range", "if-range", "if-none-match", "if-modified-since"] as const;
const RESPONSE_HEADERS = [
  "content-type", "content-length", "content-range", "accept-ranges", "etag", "last-modified",
] as const;

/** Jellyfin does not reliably check the token for these. */
const ANONYMOUS_KINDS: ReadonlySet<RouteKind> = new Set(["image", "video", "playlist", "segment", "subtitles"]);
const VIDEO_ITEM = /^\/Videos\/([^/]+)\//i;

const REWRITERS: Partial<Record<RouteKind, (text: string) => string>> = {
  playlist: stripCredentials,
  "playback-info": stripCredentialsFromJson,
};

function pick(headers: IncomingHttpHeaders, names: readonly string[]): OutgoingHttpHeaders {
  return Object.fromEntries(names.flatMap((name) => (headers[name] === undefined ? [] : [[name, headers[name]]])));
}

function cacheControl(kind: RouteKind, query: URLSearchParams): string {
  // Image URLs carry a tag that changes together with the picture.
  if (kind === "image" && [...query.keys()].some((name) => name.toLowerCase() === "tag")) return "private, max-age=2592000";
  return kind === "image" || kind === "video" ? "private, no-cache" : "no-store";
}

export interface ProxyDependencies {
  jellyfin: JellyfinClient;
  sessions: SessionStore;
  access: AccessChecker;
  /** Searches and downloads use up the allowance of the operator's account at the subtitle provider. */
  remoteSubtitles: RateLimiter;
}

export async function proxyToJellyfin(
  { jellyfin, sessions, access, remoteSubtitles }: ProxyDependencies,
  request: IncomingMessage, response: ServerResponse, rawPath: string, search: string, clientIp: string,
): Promise<void> {
  const session = sessions.read(request);
  if (!session) throw new HttpError(401, "unauthorized", "Sign in first.");

  const method = request.method ?? "GET";
  const route = matchRoute(method, rawPath);
  if (!route) throw new HttpError(404, "not-found", "Unknown address.");
  if (route === "method-not-allowed") throw new HttpError(405, "unknown", "This method is not allowed here.");

  const { path, kind } = route;
  const query = cleanQuery(search);

  if (kind === "remote-subtitles") {
    const wait = remoteSubtitles.consume(rateLimitKey(clientIp));
    if (wait > 0) {
      throw new HttpError(429, "rate-limited", "Too many subtitle requests. Try again later.", { "Retry-After": String(wait) });
    }
  }

  if (ANONYMOUS_KINDS.has(kind)) {
    try {
      await access.assert(session, clientIp, VIDEO_ITEM.exec(path)?.[1]);
    } catch (error) {
      if (error instanceof HttpError && error.status === 401) sessions.clear(response);
      throw error;
    }
  }

  const abort = new AbortController();
  response.on("close", () => {
    if (!response.writableFinished) abort.abort();
  });

  const body = method === "POST" ? await readBody(request, MAX_BODY_BYTES) : undefined;
  const rewrite = REWRITERS[kind];
  const isMedia = kind === "video" || kind === "segment" || kind === "playlist" || kind === "subtitles";
  const upstream = await jellyfin.open({
    method, path, query, body,
    auth: session,
    clientIp,
    headers: {
      // Conditional and partial requests refer to the original bytes, which a rewritten answer does not have.
      ...pick(request.headers, rewrite ? ["accept"] : REQUEST_HEADERS),
      ...(body?.length && { "Content-Type": "application/json" }),
    },
    signal: abort.signal,
    ...(kind === "remote-subtitles" && { timeoutMs: PROVIDER_TIMEOUT_MS, idleTimeoutMs: PROVIDER_TIMEOUT_MS }),
    ...(isMedia && { timeoutMs: MEDIA_TIMEOUT_MS, idleTimeoutMs: MEDIA_IDLE_TIMEOUT_MS }),
  });

  const status = upstream.statusCode ?? 502;
  if (!(status >= 200 && status < 300) && status !== 304 && status !== 416) {
    upstream.destroy();
    if (status === 401) sessions.clear(response);
    throw toHttpError(status);
  }

  response.setHeader("Cache-Control", cacheControl(kind, query));
  response.setHeader("Content-Security-Policy", PROXY_CONTENT_SECURITY_POLICY);
  if (rewrite && method !== "HEAD") {
    const text = Buffer.from(rewrite(await readText(upstream)));
    response.writeHead(status, { ...pick(upstream.headers, ["content-type"]), "Content-Length": text.length });
    response.end(text);
    return;
  }
  response.writeHead(status, pick(upstream.headers, RESPONSE_HEADERS));
  await pipeline(upstream, response);
}

function toHttpError(status: number): HttpError {
  if (status === 401) return new HttpError(401, "unauthorized", "Your session has ended. Sign in again.");
  if (status === 403) return new HttpError(403, "forbidden", "Your account is not allowed to do this.");
  if (status === 404) return new HttpError(404, "not-found", "This item does not exist.");
  if (status === 502 || status === 503 || status === 504) return new HttpError(502, "unreachable", "Jellyfin is not ready.");
  return new HttpError(status >= 400 && status < 500 ? status : 502, "unknown", "Jellyfin could not process the request.");
}
