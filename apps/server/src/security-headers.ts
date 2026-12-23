import type { ServerResponse } from "node:http";

const CONTENT_SECURITY_POLICY = [
  "default-src 'none'",
  "script-src 'self'",
  // Radix and React set inline styles, which cannot run code.
  "style-src 'self' 'unsafe-inline'",
  "img-src 'self' blob: data:",
  "font-src 'self'",
  "connect-src 'self'",
  // hls.js feeds the video element from a blob and starts its worker from one.
  "media-src 'self' blob:",
  "worker-src 'self' blob:",
  "manifest-src 'self'",
  "form-action 'self'",
  "base-uri 'none'",
  "frame-ancestors 'none'",
].join("; ");

const PERMISSIONS_POLICY = [
  "autoplay=(self)", "fullscreen=(self)", "picture-in-picture=(self)", "screen-wake-lock=(self)",
  "camera=()", "microphone=()", "geolocation=()", "payment=()", "usb=()",
].join(", ");

/** Upstream files are never meant to be opened as a document of this origin. */
export const PROXY_CONTENT_SECURITY_POLICY = "default-src 'none'; frame-ancestors 'none'; sandbox";

export function setSecurityHeaders(response: ServerResponse, https: boolean): void {
  response.setHeader("Content-Security-Policy", CONTENT_SECURITY_POLICY);
  response.setHeader("Permissions-Policy", PERMISSIONS_POLICY);
  response.setHeader("X-Content-Type-Options", "nosniff");
  response.setHeader("X-Frame-Options", "DENY");
  response.setHeader("Referrer-Policy", "no-referrer");
  response.setHeader("Cross-Origin-Opener-Policy", "same-origin");
  response.setHeader("Cross-Origin-Resource-Policy", "same-origin");
  if (https) response.setHeader("Strict-Transport-Security", "max-age=31536000");
}
