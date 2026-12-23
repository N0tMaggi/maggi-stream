import type { IncomingMessage } from "node:http";
import { HttpError } from "./http.ts";

/**
 * Second line of defence next to the `SameSite=Strict` cookie. Browsers always
 * send at least one of these headers with a state changing request.
 */
export function assertSameOrigin(request: IncomingMessage): void {
  const site = request.headers["sec-fetch-site"];
  const allowed = site === undefined ? originMatchesHost(request) : site === "same-origin";
  if (!allowed) throw new HttpError(403, "forbidden", "Requests from other sites are not allowed.");
}

function originMatchesHost(request: IncomingMessage): boolean {
  const { origin, host } = request.headers;
  return host !== undefined && URL.parse(origin ?? "")?.host === host.toLowerCase();
}
