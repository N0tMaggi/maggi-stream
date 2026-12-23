import { createServer, request as httpRequest } from "node:http";
import type { IncomingHttpHeaders, IncomingMessage, RequestListener, Server } from "node:http";
import type { AddressInfo } from "node:net";
import { createApp } from "../src/app.ts";
import { loadConfig } from "../src/config.ts";
import type { LogFields } from "../src/log.ts";
import { StaticFiles } from "../src/static-files.ts";

export const TOKEN = "f00dfeedf00dfeedf00dfeedf00dfeed";
export const ITEM = "0123456789abcdef0123456789abcdef";

export interface Answer {
  status: number;
  headers: IncomingHttpHeaders;
  body: string;
}

interface CallOptions {
  method?: string;
  headers?: Record<string, string>;
  body?: string;
}

/** Sends the path byte for byte, which `fetch` would normalise. */
export function call(port: number, path: string, { method = "GET", headers = {}, body }: CallOptions = {}): Promise<Answer> {
  return new Promise((resolve, reject) => {
    const request = httpRequest({ host: "127.0.0.1", port, path, method, headers }, (response) => {
      const chunks: Buffer[] = [];
      response.on("data", (chunk: Buffer) => chunks.push(chunk));
      response.on("end", () => resolve({
        status: response.statusCode ?? 0, headers: response.headers, body: Buffer.concat(chunks).toString("utf8"),
      }));
      response.on("error", reject);
    });
    request.on("error", reject);
    request.end(body);
  });
}

async function listen(server: Server): Promise<number> {
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  return (server.address() as AddressInfo).port;
}

const close = (server: Server): Promise<void> => new Promise((resolve) => {
  server.close(() => resolve());
  server.closeAllConnections();
});

export interface Harness {
  port: number;
  /** Requests that reached the fake Jellyfin server. */
  upstream: { method: string; url: string; headers: IncomingHttpHeaders; body: string }[];
  logs: { message: string; fields: LogFields }[];
  /** Signs in and returns the `Cookie` header. */
  signIn(): Promise<string>;
  close(): Promise<void>;
}

async function readAll(request: IncomingMessage): Promise<string> {
  let body = "";
  for await (const chunk of request) body += String(chunk);
  return body;
}

export async function startHarness(
  handler: RequestListener = (_request, response) => response.end("{}"),
  env: Record<string, string> = {},
): Promise<Harness> {
  const upstream: Harness["upstream"] = [];
  const logs: Harness["logs"] = [];
  const jellyfin = createServer((request, response) => {
    void readAll(request).then((body) => {
      const url = request.url ?? "";
      upstream.push({ method: request.method ?? "", url, headers: request.headers, body });
      if (url === "/base/Users/AuthenticateByName") {
        const isValid = (JSON.parse(body) as { Pw: string }).Pw === "demo";
        response.statusCode = isValid ? 200 : 401;
        response.end(isValid ? JSON.stringify({ AccessToken: TOKEN, User: { Id: "u1", Name: "demo" } }) : "");
      } else if (url === `/base/Items/${ITEM}`) {
        // The access check that precedes every video request.
        response.end("{}");
      } else {
        handler(request, response);
      }
    });
  });
  const config = loadConfig({
    JELLYFIN_URL: `http://127.0.0.1:${await listen(jellyfin)}/base/`,
    SESSION_SECRET: "test-secret-test-secret-test-secret",
    ...env,
  });
  const app = createApp({
    config,
    staticFiles: await StaticFiles.load(config.webRoot),
    log: (_level, message, fields = {}) => logs.push({ message, fields }),
  });
  const port = await listen(app);
  return {
    port, upstream, logs,
    async signIn() {
      const answer = await signInAs(port);
      return answer.headers["set-cookie"]?.[0]?.split(";")[0] ?? "";
    },
    async close() {
      await close(app);
      await close(jellyfin);
    },
  };
}

export const SAME_ORIGIN = { "Sec-Fetch-Site": "same-origin", "Content-Type": "application/json" };

export function signInAs(port: number, username = "demo", password = "demo", headers: Record<string, string> = SAME_ORIGIN): Promise<Answer> {
  return call(port, "/api/session", { method: "POST", headers, body: JSON.stringify({ username, password }) });
}
