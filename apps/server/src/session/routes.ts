import { randomUUID } from "node:crypto";
import type { IncomingMessage, ServerResponse } from "node:http";
import { rateLimitKey } from "../client-ip.ts";
import { HttpError, readJson, sendEmpty, sendJson } from "../http.ts";
import type { JellyfinClient } from "../jellyfin.ts";
import type { Log } from "../log.ts";
import type { AccessChecker } from "../proxy/access.ts";
import type { RateLimiter } from "../rate-limit.ts";
import type { KnownDevice } from "./known-device.ts";
import type { SessionStore } from "./session-store.ts";
import type { SlowLane } from "./slow-lane.ts";

const MAX_BODY_BYTES = 4096;
const MAX_USERNAME_LENGTH = 256;
const MAX_PASSWORD_LENGTH = 1024;
const BUSY_RETRY_SECONDS = 30;

export interface SessionRouteDependencies {
  jellyfin: JellyfinClient;
  sessions: SessionStore;
  access: AccessChecker;
  loginsByIp: RateLimiter;
  loginsByNetwork: RateLimiter;
  loginsByUsername: RateLimiter;
  loginsByDevice: RateLimiter;
  /** For names with many attempts: bounds guessing from many addresses, but still lets the owner in. */
  busyUsernames: SlowLane;
  knownDevice: KnownDevice;
  log: Log;
}

interface PublicUser {
  id: string;
  name: string;
  avatarTag: string | null;
  canManageSubtitles: boolean;
}

interface JellyfinUser {
  Id?: unknown;
  Name?: unknown;
  PrimaryImageTag?: unknown;
  Policy?: { EnableSubtitleManagement?: unknown } | null;
}

function toPublicUser(dto: JellyfinUser | null | undefined): PublicUser {
  if (typeof dto?.Id !== "string" || typeof dto.Name !== "string") {
    throw new HttpError(502, "unknown", "Jellyfin sent an unexpected answer.");
  }
  return {
    id: dto.Id,
    name: dto.Name,
    avatarTag: typeof dto.PrimaryImageTag === "string" ? dto.PrimaryImageTag : null,
    canManageSubtitles: dto.Policy?.EnableSubtitleManagement === true,
  };
}

function parseCredentials(body: unknown): { username: string; password: string } {
  const { username, password } = (typeof body === "object" && body !== null ? body : {}) as Record<string, unknown>;
  if (typeof username !== "string" || typeof password !== "string"
    || !username.trim() || username.length > MAX_USERNAME_LENGTH || password.length > MAX_PASSWORD_LENGTH) {
    throw new HttpError(400, "unknown", "Enter a username and a password.");
  }
  return { username, password };
}

export class SessionRoutes {
  readonly #deps: SessionRouteDependencies;

  constructor(deps: SessionRouteDependencies) {
    this.#deps = deps;
  }

  async current(request: IncomingMessage, response: ServerResponse, clientIp: string): Promise<void> {
    const { jellyfin, sessions } = this.#deps;
    const session = sessions.read(request);
    if (!session) return sendJson(response, 200, { user: null });

    const { status, body } = await jellyfin.json({ method: "GET", path: "/Users/Me", auth: session, clientIp });
    if (status === 401) {
      sessions.clear(response);
      return sendJson(response, 200, { user: null });
    }
    if (status !== 200) throw new HttpError(502, "unreachable", "Jellyfin is not ready.");
    sessions.renew(response, session);
    sendJson(response, 200, { user: toPublicUser(body as JellyfinUser | null) });
  }

  async signIn(request: IncomingMessage, response: ServerResponse, ip: string): Promise<void> {
    const { jellyfin, sessions, loginsByIp, loginsByNetwork, loginsByUsername, loginsByDevice, busyUsernames, knownDevice, log } = this.#deps;
    const { username, password } = parseCredentials(await readJson(request, MAX_BODY_BYTES));

    const ipKey = rateLimitKey(ip);
    const usernameKey = username.trim().normalize("NFKC").toLowerCase();
    const networkKey = rateLimitKey(ip, 48);
    const wait = loginsByIp.consume(ipKey) || loginsByNetwork.consume(networkKey);
    const refuse = (seconds: number): never => {
      log("warn", "sign-in rate limited", { ip });
      throw new HttpError(429, "rate-limited", "Too many attempts. Try again later.", { "Retry-After": String(seconds) });
    };
    if (wait > 0) refuse(wait);

    // A known browser has its own allowance. Once that is used up, it queues like everybody else.
    const device = knownDevice.idFor(request, usernameKey);
    const isExempt = device !== null && loginsByDevice.consume(device) === 0;
    const isCounted = !isExempt && loginsByUsername.consume(usernameKey) === 0;
    if (!isExempt && !isCounted && !await busyUsernames.enter(usernameKey)) {
      refuse(BUSY_RETRY_SECONDS);
    }

    // Jellyfin keeps one token per device, so a new id lets every browser sign in and out on its own.
    const deviceId = randomUUID();
    const { status, body } = await jellyfin.json({
      method: "POST",
      path: "/Users/AuthenticateByName",
      auth: { deviceId },
      clientIp: ip,
      headers: { "Content-Type": "application/json" },
      body: Buffer.from(JSON.stringify({ Username: username, Pw: password })),
    });
    if (status === 401) {
      log("warn", "sign-in failed", { ip });
      throw new HttpError(401, "unauthorized", "Wrong username or password.");
    }
    if (status === 403) throw new HttpError(403, "forbidden", "This account is not allowed to sign in.");
    if (status !== 200) throw new HttpError(502, "unreachable", "Jellyfin is not ready.");

    const result = body as { AccessToken?: unknown; User?: JellyfinUser } | null;
    const user = toPublicUser(result?.User);
    if (typeof result?.AccessToken !== "string") throw new HttpError(502, "unknown", "Jellyfin sent an unexpected answer.");
    loginsByIp.refund(ipKey);
    loginsByNetwork.refund(networkKey);
    if (isCounted) loginsByUsername.refund(usernameKey);
    sessions.write(response, { token: result.AccessToken, deviceId });
    knownDevice.remember(response, usernameKey);
    sendJson(response, 200, { user });
  }

  async signOut(request: IncomingMessage, response: ServerResponse, clientIp: string): Promise<void> {
    const { jellyfin, sessions, access, log } = this.#deps;
    const session = sessions.read(request);
    sessions.clear(response);
    if (session) {
      access.forget(session);
      await jellyfin.json({ method: "POST", path: "/Sessions/Logout", auth: session, clientIp })
        .catch(() => log("warn", "sign-out did not reach jellyfin"));
    }
    sendEmpty(response);
  }
}
