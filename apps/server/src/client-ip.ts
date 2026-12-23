import type { IncomingMessage } from "node:http";
import { isIP } from "node:net";

const withoutMappedPrefix = (address: string): string => address.replace(/^::ffff:(?=\d+\.)/i, "");

/**
 * Every proxy appends the address it was contacted from, so only the last
 * `trustedProxies` entries are reliable. Anything further left can be forged.
 */
export function clientIp(request: IncomingMessage, trustedProxies: number): string {
  const direct = withoutMappedPrefix(request.socket.remoteAddress ?? "");
  const header = request.headers["x-forwarded-for"];
  if (trustedProxies === 0 || !header) return direct;
  const chain = [...String(header).split(",").map((entry) => withoutMappedPrefix(entry.trim())), direct];
  const candidate = chain[Math.max(0, chain.length - 1 - trustedProxies)] ?? "";
  return isIP(candidate) ? candidate : direct;
}

/**
 * Customers get at least a /64 and often a /48, so IPv6 clients are limited per network.
 * IPv4 addresses are returned as they are.
 */
export function rateLimitKey(ip: string, prefix: 64 | 48 = 64): string {
  if (isIP(ip) !== 6) return ip;
  const [head = "", tail] = ip.split("%", 1)[0]!.toLowerCase().split("::");
  const left = head.split(":").filter(Boolean);
  const right = tail?.split(":").filter(Boolean) ?? [];
  const groups = tail === undefined ? left : [...left, ...Array<string>(Math.max(0, 8 - left.length - right.length)).fill("0"), ...right];
  return `${groups.slice(0, prefix / 16).map((group) => group.replace(/^0+(?=.)/, "")).join(":")}::/${prefix}`;
}
