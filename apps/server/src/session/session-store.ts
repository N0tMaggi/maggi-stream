import type { IncomingMessage, ServerResponse } from "node:http";
import { Sealer } from "./seal.ts";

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
  readonly #sealer: Sealer;
  readonly #lifetime: number;
  readonly #secure: boolean;
  readonly #name: string;
  readonly #now: () => number;

  constructor({ secret, lifetimeSeconds, insecureCookie, now = Date.now }: SessionStoreOptions) {
    this.#sealer = new Sealer(secret, "session-cookie-v1");
    this.#lifetime = lifetimeSeconds;
    this.#secure = !insecureCookie;
    this.#name = insecureCookie ? "maggi_stream_dev" : "__Host-maggi_stream";
    this.#now = now;
  }

  read(request: IncomingMessage): Session | null {
    const prefix = `${this.#name}=`;
    const cookie = request.headers.cookie?.split(";").map((part) => part.trim()).find((part) => part.startsWith(prefix));
    if (!cookie) return null;
    const session = this.#sealer.open(cookie.slice(prefix.length));
    return isSession(session) && session.expiresAt > this.#seconds() ? session : null;
  }

  write(response: ServerResponse, session: Omit<Session, "expiresAt">): void {
    const sealed = this.#sealer.seal({ ...session, expiresAt: this.#seconds() + this.#lifetime });
    this.#setCookie(response, sealed, this.#lifetime);
  }

  /** Extends sessions that are past half of their lifetime. */
  renew(response: ServerResponse, session: Session): void {
    if (session.expiresAt - this.#seconds() < this.#lifetime / 2) this.write(response, session);
  }

  clear(response: ServerResponse): void {
    this.#setCookie(response, "", 0);
  }

  #setCookie(response: ServerResponse, value: string, maxAge: number): void {
    const attributes = ["Path=/", "HttpOnly", "SameSite=Strict", `Max-Age=${maxAge}`, ...(this.#secure ? ["Secure"] : [])];
    response.setHeader("Set-Cookie", [`${this.#name}=${value}`, ...attributes].join("; "));
  }

  #seconds(): number {
    return Math.floor(this.#now() / 1000);
  }
}
