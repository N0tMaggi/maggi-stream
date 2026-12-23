import type { IncomingMessage, ServerResponse } from "node:http";
import { SealedCookie } from "./sealed-cookie.ts";

export interface Session {
  /** Jellyfin access token. Never leaves the server unencrypted. */
  token: string;
  deviceId: string;
  /** Unix time in seconds. */
  expiresAt: number;
}

export interface SessionStoreOptions {
  secret: string;
  lifetimeSeconds: number;
  insecureCookie: boolean;
  now?: () => number;
}

function isSession(value: unknown): value is Session {
  if (typeof value !== "object" || value === null) return false;
  const session = value as Partial<Record<keyof Session, unknown>>;
  return typeof session.token === "string" && typeof session.deviceId === "string"
    && typeof session.expiresAt === "number";
}

/** Keeps sessions in a sealed cookie, so the server itself holds no state. */
export class SessionStore {
  readonly #cookie: SealedCookie;
  readonly #lifetime: number;
  readonly #now: () => number;

  constructor({ secret, lifetimeSeconds, insecureCookie, now = Date.now }: SessionStoreOptions) {
    this.#cookie = new SealedCookie({
      name: "maggi_stream", purpose: "session-cookie-v1", maxAgeSeconds: lifetimeSeconds, secret, insecure: insecureCookie,
    });
    this.#lifetime = lifetimeSeconds;
    this.#now = now;
  }

  read(request: IncomingMessage): Session | null {
    const session = this.#cookie.read(request);
    return isSession(session) && session.expiresAt > this.#seconds() ? session : null;
  }

  write(response: ServerResponse, session: Omit<Session, "expiresAt">): void {
    this.#cookie.write(response, { ...session, expiresAt: this.#seconds() + this.#lifetime });
  }

  /** Extends sessions that are past half of their lifetime. */
  renew(response: ServerResponse, session: Session): void {
    if (session.expiresAt - this.#seconds() < this.#lifetime / 2) this.write(response, session);
  }

  clear(response: ServerResponse): void {
    this.#cookie.clear(response);
  }

  #seconds(): number {
    return Math.floor(this.#now() / 1000);
  }
}
