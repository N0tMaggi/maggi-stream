import type { IncomingMessage, ServerResponse } from "node:http";
import { Sealer } from "./seal.ts";

export interface SealedCookieOptions {
  name: string;
  secret: string;
  /** Separates keys, so that one cookie can never be passed off as another. */
  purpose: string;
  maxAgeSeconds: number;
  insecure: boolean;
}

/** An encrypted cookie that only this server can read or create. */
export class SealedCookie {
  readonly #sealer: Sealer;
  readonly #name: string;
  readonly #maxAge: number;
  readonly #secure: boolean;

  constructor({ name, secret, purpose, maxAgeSeconds, insecure }: SealedCookieOptions) {
    this.#sealer = new Sealer(secret, purpose);
    this.#name = insecure ? `${name}_dev` : `__Host-${name}`;
    this.#maxAge = maxAgeSeconds;
    this.#secure = !insecure;
  }

  read(request: IncomingMessage): unknown {
    const prefix = `${this.#name}=`;
    const cookie = request.headers.cookie?.split(";").map((part) => part.trim()).find((part) => part.startsWith(prefix));
    return cookie ? this.#sealer.open(cookie.slice(prefix.length)) : null;
  }

  write(response: ServerResponse, value: unknown): void {
    this.#set(response, this.#sealer.seal(value), this.#maxAge);
  }

  clear(response: ServerResponse): void {
    this.#set(response, "", 0);
  }

  #set(response: ServerResponse, value: string, maxAge: number): void {
    const attributes = ["Path=/", "HttpOnly", "SameSite=Strict", `Max-Age=${maxAge}`, ...(this.#secure ? ["Secure"] : [])];
    response.appendHeader("Set-Cookie", [`${this.#name}=${value}`, ...attributes].join("; "));
  }
}
