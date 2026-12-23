import type { JellyfinClient } from "./jellyfin.ts";

const FALLBACK = "Jellyfin";
const FRESH_MS = 10 * 60_000;
const RETRY_MS = 15_000;

/** Display name of the Jellyfin server, cached because every visitor asks for it. */
export class ServerName {
  readonly #jellyfin: JellyfinClient;
  readonly #deviceId: string;
  #name = FALLBACK;
  #validUntil = 0;
  #pending: Promise<void> | null = null;

  constructor(jellyfin: JellyfinClient, deviceId: string) {
    this.#jellyfin = jellyfin;
    this.#deviceId = deviceId;
  }

  async get(): Promise<string> {
    if (Date.now() >= this.#validUntil) {
      this.#pending ??= this.#refresh().finally(() => { this.#pending = null; });
      await this.#pending;
    }
    return this.#name;
  }

  async #refresh(): Promise<void> {
    const answer = await this.#jellyfin
      .json({ method: "GET", path: "/System/Info/Public", auth: { deviceId: this.#deviceId }, timeoutMs: 3_000 })
      .catch(() => null);
    const name = (answer?.body as { ServerName?: unknown } | null | undefined)?.ServerName;
    const isValid = typeof name === "string" && name !== "";
    if (isValid) this.#name = name;
    this.#validUntil = Date.now() + (isValid ? FRESH_MS : RETRY_MS);
  }
}
