import { randomUUID } from "node:crypto";
import { createServer } from "node:http";
import type { IncomingMessage, Server, ServerResponse } from "node:http";
import { clientIp } from "./client-ip.ts";
import type { Config } from "./config.ts";
import { HttpError, sendJson } from "./http.ts";
import { JellyfinClient } from "./jellyfin.ts";
import type { Log } from "./log.ts";
import { AccessChecker } from "./proxy/access.ts";
import { proxyToJellyfin } from "./proxy/proxy.ts";
import { RateLimiter } from "./rate-limit.ts";
import { assertSameOrigin } from "./same-origin.ts";
import { setSecurityHeaders } from "./security-headers.ts";
import { ServerName } from "./server-name.ts";
import { KnownDevice } from "./session/known-device.ts";
import { SessionRoutes } from "./session/routes.ts";
import { SessionStore } from "./session/session-store.ts";
import { SlowLane } from "./session/slow-lane.ts";
import type { StaticFiles } from "./static-files.ts";

const PRODUCT_NAME = "maggi-stream";
const PROXY_PREFIX = "/api/jf";
const LOGIN_WINDOW_MS = 15 * 60_000;
const LOGINS_PER_IP = 10;
const LOGINS_PER_NETWORK = 40;
const LOGINS_PER_DEVICE = 10;
/** Above this, attempts for the name have to queue. */
const LOGINS_PER_USERNAME = 30;
const REMOTE_SUBTITLE_WINDOW_MS = 10 * 60_000;
const REMOTE_SUBTITLES_PER_IP = 40;
const MAX_LOGGED_PATH = 200;

const SAFE_METHODS: ReadonlySet<string | undefined> = new Set(["GET", "HEAD"]);

export interface AppDependencies {
  config: Config;
  staticFiles: StaticFiles;
  log: Log;
}

export function createApp({ config, staticFiles, log }: AppDependencies): Server {
  const jellyfin = new JellyfinClient(config.jellyfinUrl);
  const serverName = new ServerName(jellyfin, randomUUID());
  const sessions = new SessionStore({
    secret: config.sessionSecret, lifetimeSeconds: config.sessionSeconds, insecureCookie: config.insecureCookie,
  });
  const access = new AccessChecker({ jellyfin });
  const remoteSubtitles = new RateLimiter({ limit: REMOTE_SUBTITLES_PER_IP, windowMs: REMOTE_SUBTITLE_WINDOW_MS });
  const sessionRoutes = new SessionRoutes({
    jellyfin, sessions, access, log,
    loginsByIp: new RateLimiter({ limit: LOGINS_PER_IP, windowMs: LOGIN_WINDOW_MS }),
    loginsByNetwork: new RateLimiter({ limit: LOGINS_PER_NETWORK, windowMs: LOGIN_WINDOW_MS }),
    loginsByUsername: new RateLimiter({ limit: LOGINS_PER_USERNAME, windowMs: LOGIN_WINDOW_MS }),
    loginsByDevice: new RateLimiter({ limit: LOGINS_PER_DEVICE, windowMs: LOGIN_WINDOW_MS }),
    knownDevice: new KnownDevice({ secret: config.sessionSecret, insecureCookie: config.insecureCookie }),
    busyUsernames: new SlowLane({ intervalMs: 2_000, maxWaiting: 5 }),
  });

  async function route(request: IncomingMessage, response: ServerResponse, path: string, search: string): Promise<void> {
    if (path !== "/api" && !path.startsWith("/api/")) {
      if (path === "/healthz") return sendJson(response, 200, { status: "ok" });
      return staticFiles.serve(request, response, path);
    }
    const ip = clientIp(request, config.trustedProxies);
    if (!SAFE_METHODS.has(request.method)) assertSameOrigin(request);
    if (path.startsWith(`${PROXY_PREFIX}/`)) {
      return proxyToJellyfin(
        { jellyfin, sessions, access, remoteSubtitles }, request, response, path.slice(PROXY_PREFIX.length), search, ip,
      );
    }
    switch (`${request.method} ${path}`) {
      case "GET /api/config":
        return sendJson(response, 200, { productName: PRODUCT_NAME, serverName: await serverName.get() });
      case "GET /api/session":
        return sessionRoutes.current(request, response, ip);
      case "POST /api/session":
        return sessionRoutes.signIn(request, response, ip);
      case "DELETE /api/session":
        return sessionRoutes.signOut(request, response, ip);
      default:
        throw new HttpError(404, "not-found", "Unknown address.");
    }
  }

  async function handle(request: IncomingMessage, response: ServerResponse): Promise<void> {
    const startedAt = performance.now();
    const [path = "/", search = ""] = splitUrl(request.url ?? "/");
    response.on("close", () => {
      log("info", "request", {
        method: request.method,
        path: path.slice(0, MAX_LOGGED_PATH),
        status: response.headersSent ? response.statusCode : 499,
        ms: Math.round(performance.now() - startedAt),
        ...(!response.writableFinished && { aborted: true }),
      });
    });
    setSecurityHeaders(response, !config.insecureCookie);
    try {
      await route(request, response, path, search);
    } catch (error) {
      fail(response, error);
    }
  }

  function fail(response: ServerResponse, error: unknown): void {
    // Once the body has started, or the visitor is gone, closing the connection is the only honest signal.
    if (response.headersSent || response.destroyed) {
      response.destroy();
      return;
    }
    const known = error instanceof HttpError ? error : new HttpError(500, "unknown", "Something went wrong.");
    if (known !== error) log("error", "unexpected error", { reason: error instanceof Error ? error.stack : String(error) });
    for (const [name, value] of Object.entries(known.headers)) response.setHeader(name, value);
    sendJson(response, known.status, { error: { code: known.code, message: known.message } });
  }

  const server = createServer({
    headersTimeout: 15_000,
    requestTimeout: 30_000,
    // Longer than the 60 s that nginx keeps idle upstream connections.
    keepAliveTimeout: 75_000,
  }, (request, response) => void handle(request, response));
  server.on("close", () => jellyfin.close());
  return server;
}

function splitUrl(url: string): [path: string, search: string] {
  const mark = url.indexOf("?");
  return mark === -1 ? [url, ""] : [url.slice(0, mark), url.slice(mark + 1)];
}
