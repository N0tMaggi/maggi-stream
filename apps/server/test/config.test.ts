import { describe, expect, it } from "vitest";
import { loadConfig } from "../src/config.ts";

const VALID = { JELLYFIN_URL: "http://jellyfin:8096", SESSION_SECRET: "x".repeat(32) };

describe("loadConfig", () => {
  it("fills in safe defaults", () => {
    expect(loadConfig(VALID)).toMatchObject({ host: "127.0.0.1", port: 3080, trustedProxies: 0, insecureCookie: false });
  });

  it("reports every problem at once", () => {
    expect(() => loadConfig({ SESSION_SECRET: "short", PORT: "70000", TRUSTED_PROXIES: "yes" }))
      .toThrow(/JELLYFIN_URL[\s\S]*SESSION_SECRET[\s\S]*TRUSTED_PROXIES|JELLYFIN_URL[\s\S]*SESSION_SECRET[\s\S]*PORT/);
  });

  it.each(["ftp://host", "jellyfin", "http://user:pw@host", "http://host/?a=1"])("rejects the address %s", (url) => {
    expect(() => loadConfig({ ...VALID, JELLYFIN_URL: url })).toThrow(/JELLYFIN_URL/);
  });

  it("allows the insecure cookie on loopback addresses only", () => {
    expect(loadConfig({ ...VALID, DEV_INSECURE_COOKIE: "1" }).insecureCookie).toBe(true);
    expect(() => loadConfig({ ...VALID, DEV_INSECURE_COOKIE: "1", HOST: "0.0.0.0" })).toThrow(/DEV_INSECURE_COOKIE/);
  });
});
