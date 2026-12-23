import { Agent as HttpAgent, request as httpRequest } from "node:http";
import type { IncomingMessage, OutgoingHttpHeaders } from "node:http";
import { Agent as HttpsAgent, request as httpsRequest } from "node:https";
import { HttpError } from "./http.ts";
import type { Session } from "./session/session-store.ts";

const CLIENT = "maggi-stream";
const DEVICE = "Web browser";
const VERSION = "0.1.0";

const JSON_TIMEOUT_MS = 20_000;
/** Closes unused connections before Jellyfin does, so that no request ends up on a dead one. */
const AGENT_OPTIONS = { keepAlive: true, timeout: 60_000 };
const MAX_TEXT_BYTES = 16 * 1024 * 1024;

export interface JellyfinRequest {
  method: string;
  /** Path below the configured server address, starting with a slash. */
  path: string;
  query?: URLSearchParams;
  auth: Pick<Session, "deviceId"> & Partial<Pick<Session, "token">>;
  /** Address of the visitor. Jellyfin needs it to apply its rules for remote access. */
  clientIp?: string;
  headers?: OutgoingHttpHeaders;
  body?: Buffer;
  /** Time until the response headers have to arrive. */
  timeoutMs?: number;
  /** Time without any transferred data. */
  idleTimeoutMs?: number;
  signal?: AbortSignal;
}

function authorization({ deviceId, token }: JellyfinRequest["auth"]): string {
  const fields = { Client: CLIENT, Device: DEVICE, DeviceId: deviceId, Version: VERSION, ...(token && { Token: token }) };
  return `MediaBrowser ${Object.entries(fields).map(([name, value]) => `${name}="${encodeURIComponent(value)}"`).join(", ")}`;
}

/** Sends requests to the one configured Jellyfin server and nowhere else. Redirects are not followed. */
export class JellyfinClient {
  readonly #base: URL;
  readonly #agent: HttpAgent | HttpsAgent;

  constructor(base: URL) {
    this.#base = base;
    this.#agent = base.protocol === "https:" ? new HttpsAgent(AGENT_OPTIONS) : new HttpAgent(AGENT_OPTIONS);
  }

  /** Resolves as soon as the response headers are there. */
  open(options: JellyfinRequest): Promise<IncomingMessage> {
    const { method, path, query, auth, clientIp, headers, body, timeoutMs = JSON_TIMEOUT_MS, idleTimeoutMs = JSON_TIMEOUT_MS, signal } = options;
    const search = query?.toString();
    const send = this.#base.protocol === "https:" ? httpsRequest : httpRequest;
    return new Promise((resolve, reject) => {
      const request = send({
        protocol: this.#base.protocol,
        hostname: this.#base.hostname.replace(/^\[|\]$/g, ""),
        port: this.#base.port,
        method,
        path: `${this.#base.pathname.replace(/\/+$/, "")}${path}${search ? `?${search}` : ""}`,
        agent: this.#agent,
        signal,
        timeout: idleTimeoutMs,
        headers: {
          ...headers,
          Authorization: authorization(auth),
          ...(clientIp && { "X-Forwarded-For": clientIp }),
          ...(method === "POST" && { "Content-Length": body?.length ?? 0 }),
        },
      });
      const giveUp = () => request.destroy(new HttpError(504, "unreachable", "Jellyfin takes too long to answer."));
      const timer = setTimeout(giveUp, timeoutMs);
      request.on("timeout", giveUp);
      request.on("response", (response) => {
        clearTimeout(timer);
        resolve(response);
      });
      request.on("error", (cause) => {
        clearTimeout(timer);
        reject(cause instanceof HttpError ? cause : new HttpError(502, "unreachable", "Jellyfin cannot be reached."));
      });
      request.end(body);
    });
  }

  /** For small answers that the server itself needs. */
  async json(options: JellyfinRequest): Promise<{ status: number; body: unknown }> {
    const response = await this.open(options);
    const text = await readText(response);
    const status = response.statusCode ?? 502;
    if (status < 200 || status > 299) return { status, body: null };
    try {
      return { status, body: text ? JSON.parse(text) : null };
    } catch {
      throw new HttpError(502, "unknown", "Jellyfin sent an unexpected answer.");
    }
  }

  close(): void {
    this.#agent.destroy();
  }
}

export async function readText(response: IncomingMessage): Promise<string> {
  const chunks: Buffer[] = [];
  let size = 0;
  try {
    for await (const chunk of response as AsyncIterable<Buffer>) {
      size += chunk.length;
      if (size > MAX_TEXT_BYTES) throw new Error("Answer too large");
      chunks.push(chunk);
    }
  } catch {
    throw new HttpError(502, "unreachable", "Jellyfin sent an incomplete answer.");
  }
  return Buffer.concat(chunks).toString("utf8");
}
