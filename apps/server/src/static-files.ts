import { createHash } from "node:crypto";
import { readdir, readFile } from "node:fs/promises";
import type { IncomingMessage, ServerResponse } from "node:http";
import { extname, join, relative, sep } from "node:path";
import { HttpError } from "./http.ts";

const CONTENT_TYPES: Readonly<Record<string, string>> = {
  ".css": "text/css; charset=utf-8",
  ".html": "text/html; charset=utf-8",
  ".ico": "image/x-icon",
  ".js": "text/javascript; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".txt": "text/plain; charset=utf-8",
  ".wasm": "application/wasm",
  ".webmanifest": "application/manifest+json",
  ".webp": "image/webp",
  ".woff2": "font/woff2",
};
const INDEX = "/index.html";
const HASHED_ASSETS = "/assets/";

interface StaticFile {
  content: Buffer;
  etag: string;
  headers: Readonly<Record<string, string>>;
}

function cacheControl(path: string): string {
  if (path.startsWith(HASHED_ASSETS)) return "public, max-age=31536000, immutable";
  return path === INDEX ? "no-cache" : "public, max-age=3600";
}

/**
 * Serves the web build from memory. Requests are looked up in a fixed list, so
 * no path from a visitor ever reaches the file system.
 */
export class StaticFiles {
  readonly #files: ReadonlyMap<string, StaticFile>;

  private constructor(files: ReadonlyMap<string, StaticFile>) {
    this.#files = files;
  }

  static async load(root: string): Promise<StaticFiles> {
    const entries = await readdir(root, { recursive: true, withFileTypes: true }).catch(() => []);
    const files = await Promise.all(entries
      .filter((entry) => entry.isFile() && CONTENT_TYPES[extname(entry.name)])
      .map(async (entry): Promise<[string, StaticFile]> => {
        const file = join(entry.parentPath, entry.name);
        const path = `/${relative(root, file).split(sep).join("/")}`;
        const content = await readFile(file);
        const etag = `"${createHash("sha256").update(content).digest("base64url").slice(0, 22)}"`;
        const type = CONTENT_TYPES[extname(entry.name)] ?? "";
        return [path, { content, etag, headers: { "Content-Type": type, "Cache-Control": cacheControl(path), ETag: etag } }];
      }));
    return new StaticFiles(new Map(files));
  }

  get isEmpty(): boolean {
    return !this.#files.has(INDEX);
  }

  serve(request: IncomingMessage, response: ServerResponse, path: string): void {
    if (request.method !== "GET" && request.method !== "HEAD") {
      throw new HttpError(405, "unknown", "This method is not allowed here.", { Allow: "GET, HEAD" });
    }
    // Paths without a file extension belong to the router of the single page app.
    const file = this.#files.get(path) ?? (extname(path) ? undefined : this.#files.get(INDEX));
    if (!file) throw new HttpError(404, "not-found", "Not found.");
    if (request.headers["if-none-match"]?.includes(file.etag)) {
      response.writeHead(304, file.headers);
      response.end();
      return;
    }
    response.writeHead(200, { ...file.headers, "Content-Length": file.content.length });
    response.end(request.method === "HEAD" ? undefined : file.content);
  }
}
