import type { IncomingMessage, ServerResponse } from "node:http";
import { SealedCookie } from "./sealed-cookie.ts";

const YEAR_SECONDS = 365 * 24 * 60 * 60;

/**
 * Remembers which account a browser last signed in to. It grants nothing by
 * itself, but lets the owner in while strangers keep the username busy.
 */
export class KnownDevice {
  readonly #cookie: SealedCookie;

  constructor({ secret, insecureCookie }: { secret: string; insecureCookie: boolean }) {
    this.#cookie = new SealedCookie({
      name: "maggi_stream_device", purpose: "known-device-v1", maxAgeSeconds: YEAR_SECONDS, secret, insecure: insecureCookie,
    });
  }

  isKnown(request: IncomingMessage, usernameKey: string): boolean {
    return this.#cookie.read(request) === usernameKey;
  }

  remember(response: ServerResponse, usernameKey: string): void {
    this.#cookie.write(response, usernameKey);
  }
}
