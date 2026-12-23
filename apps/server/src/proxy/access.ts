import { createHash } from "node:crypto";
import { HttpError } from "../http.ts";
import type { JellyfinClient } from "../jellyfin.ts";
import type { Session } from "../session/session-store.ts";

const VALID_FOR_MS = 45_000;
const MAX_ENTRIES = 5_000;

export interface AccessCheckerOptions {
  jellyfin: Pick<JellyfinClient, "json">;
  now?: () => number;
}

/**
 * Jellyfin serves images, videos and segments to anyone who knows their id.
 * This asks an endpoint that does check the token first, and remembers a
 * positive answer briefly, so that revoked sessions and hidden items stay closed.
 */
export class AccessChecker {
  readonly #jellyfin: AccessCheckerOptions["jellyfin"];
  readonly #now: () => number;
  /** Positive answers and running checks by session and path, oldest first. */
  readonly #entries = new Map<string, { until: number; check: Promise<void> }>();

  constructor({ jellyfin, now = Date.now }: AccessCheckerOptions) {
    this.#jellyfin = jellyfin;
    this.#now = now;
  }

  /** Rejects with an `HttpError` unless the session is valid and, if given, may see the item. */
  async assert(session: Session, clientIp: string, itemId?: string): Promise<void> {
    const path = itemId ? `/Items/${itemId}` : "/Users/Me";
    const key = `${sessionKey(session)} ${path}`;
    const known = this.#entries.get(key);
    if (known && known.until > this.#now()) return known.check;

    const entry = { until: this.#now() + VALID_FOR_MS, check: this.#ask(session, clientIp, path) };
    this.#entries.delete(key);
    this.#prune();
    this.#entries.set(key, entry);
    try {
      await entry.check;
    } catch (error) {
      if (this.#entries.get(key) === entry) this.#entries.delete(key);
      throw error;
    }
  }

  forget(session: Session): void {
    const prefix = `${sessionKey(session)} `;
    for (const key of this.#entries.keys()) if (key.startsWith(prefix)) this.#entries.delete(key);
  }

  async #ask(session: Session, clientIp: string, path: string): Promise<void> {
    const { status } = await this.#jellyfin.json({ method: "GET", path, auth: session, clientIp });
    if (status === 200) return;
    if (status === 401) throw new HttpError(401, "unauthorized", "Your session has ended. Sign in again.");
    if (status >= 500) throw new HttpError(502, "unreachable", "Jellyfin is not ready.");
    throw new HttpError(404, "not-found", "This item does not exist.");
  }

  #prune(): void {
    for (const [key, { until }] of this.#entries) {
      if (until > this.#now() && this.#entries.size < MAX_ENTRIES) break;
      this.#entries.delete(key);
    }
  }
}

const sessionKey = ({ token }: Session): string => createHash("sha256").update(token).digest("base64url");
