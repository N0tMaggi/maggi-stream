import { randomUUID } from "node:crypto";
import type { IncomingMessage, ServerResponse } from "node:http";
import { SealedCookie } from "./sealed-cookie.ts";

const LIFETIME_SECONDS = 180 * 24 * 60 * 60;

interface Device {
  id: string;
  usernameKey: string;
  /** Unix time in milliseconds. */
  expiresAt: number;
}

function isDevice(value: unknown): value is Device {
  if (typeof value !== "object" || value === null) return false;
  const device = value as Partial<Record<keyof Device, unknown>>;
  return typeof device.id === "string" && typeof device.usernameKey === "string" && typeof device.expiresAt === "number";
}

export interface KnownDeviceOptions {
  secret: string;
  insecureCookie: boolean;
  now?: () => number;
}

/**
 * Remembers which account a browser last signed in to. It grants nothing by
 * itself, but lets the owner in while strangers keep the username busy.
 */
export class KnownDevice {
  readonly #cookie: SealedCookie;
  readonly #now: () => number;

  constructor({ secret, insecureCookie, now = Date.now }: KnownDeviceOptions) {
    this.#now = now;
    this.#cookie = new SealedCookie({
      name: "maggi_stream_device", purpose: "known-device-v2", maxAgeSeconds: LIFETIME_SECONDS, secret, insecure: insecureCookie,
    });
  }

  /** Id of a browser that signed in to this account before. Attempts have to be limited by it. */
  idFor(request: IncomingMessage, usernameKey: string): string | null {
    const device = this.#cookie.read(request);
    return isDevice(device) && device.usernameKey === usernameKey && device.expiresAt > this.#now() ? device.id : null;
  }

  remember(response: ServerResponse, usernameKey: string): void {
    const device: Device = { id: randomUUID(), usernameKey, expiresAt: this.#now() + LIFETIME_SECONDS * 1000 };
    this.#cookie.write(response, device);
  }
}
