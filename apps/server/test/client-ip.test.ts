import type { IncomingMessage } from "node:http";
import { describe, expect, it } from "vitest";
import { clientIp, rateLimitKey } from "../src/client-ip.ts";

const request = (remoteAddress: string, forwarded?: string) =>
  ({ socket: { remoteAddress }, headers: { "x-forwarded-for": forwarded } }) as unknown as IncomingMessage;

describe("clientIp", () => {
  it("ignores the header without trusted proxies", () => {
    expect(clientIp(request("::ffff:10.0.0.1", "1.1.1.1"), 0)).toBe("10.0.0.1");
  });

  it("takes the entry written by the outermost trusted proxy", () => {
    expect(clientIp(request("127.0.0.1", "6.6.6.6, 1.1.1.1"), 1)).toBe("1.1.1.1");
    expect(clientIp(request("127.0.0.1", "6.6.6.6, 1.1.1.1, 10.0.0.2"), 2)).toBe("1.1.1.1");
  });

  it("falls back to the connection when the entry is not an address", () => {
    expect(clientIp(request("127.0.0.1", "nonsense"), 1)).toBe("127.0.0.1");
  });
});

describe("rateLimitKey", () => {
  it("groups IPv6 addresses by /64", () => {
    expect(rateLimitKey("2001:db8:1:2:3:4:5:6")).toBe("2001:db8:1:2::/64");
    expect(rateLimitKey("2001:0db8::1")).toBe(rateLimitKey("2001:db8::ffff"));
    expect(rateLimitKey("2001:db8:1:3::1")).not.toBe(rateLimitKey("2001:db8:1:2::1"));
  });

  it("groups by /48 on request", () => {
    expect(rateLimitKey("2001:db8:1:2::1", 48)).toBe(rateLimitKey("2001:db8:1:ff::1", 48));
  });

  it("keeps IPv4 addresses", () => {
    expect(rateLimitKey("1.2.3.4")).toBe("1.2.3.4");
  });
});
