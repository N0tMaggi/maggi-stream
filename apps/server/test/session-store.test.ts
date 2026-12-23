import type { IncomingMessage, ServerResponse } from "node:http";
import { describe, expect, it } from "vitest";
import { SessionStore } from "../src/session/session-store.ts";
import type { SessionStoreOptions } from "../src/session/session-store.ts";

const SESSION = { token: "secret-token", deviceId: "device" };

function setup(options: Partial<SessionStoreOptions> = {}) {
  const clock = { now: 1_000_000 };
  const store = new SessionStore({
    secret: "s".repeat(32), lifetimeSeconds: 100, insecureCookie: false, now: () => clock.now, ...options,
  });
  const write = (action: (response: ServerResponse) => void): string => {
    let header = "";
    action({ appendHeader: (_name: string, value: string) => { header = value; } } as unknown as ServerResponse);
    return header;
  };
  const read = (cookie: string) => store.read({ headers: { cookie } } as IncomingMessage);
  return { clock, store, write, read };
}

describe("SessionStore", () => {
  it("round-trips a session without exposing the token", () => {
    const { store, write, read } = setup();
    const header = write((response) => store.write(response, SESSION));
    expect(header).toMatch(/^__Host-maggi_stream=[\w-]+; Path=\/; HttpOnly; SameSite=Strict; Max-Age=100; Secure$/);
    expect(Buffer.from(header.split(/[=;]/)[1] ?? "", "base64url").toString("latin1")).not.toContain("secret-token");
    expect(read(`other=1; ${header.split(";")[0]}`)).toMatchObject(SESSION);
  });

  it("rejects a cookie with any changed byte", () => {
    const { store, write, read } = setup();
    const [name = "", value = ""] = (write((response) => store.write(response, SESSION)).split(";")[0] ?? "").split("=");
    const bytes = Buffer.from(value, "base64url");
    for (let index = 0; index < bytes.length; index += 1) {
      const changed = Buffer.from(bytes);
      changed[index] = changed[index]! ^ 1;
      expect(read(`${name}=${changed.toString("base64url")}`)).toBeNull();
    }
    expect(read(`${name}=`)).toBeNull();
    expect(read(`${name}=abc`)).toBeNull();
  });

  it("rejects cookies from another secret and expired ones", () => {
    const first = setup();
    const cookie = first.write((response) => first.store.write(response, SESSION)).split(";")[0] ?? "";
    expect(setup({ secret: "t".repeat(32) }).read(cookie)).toBeNull();
    first.clock.now += 100_000;
    expect(first.read(cookie)).toBeNull();
  });

  it("renews only in the second half of the lifetime", () => {
    const { clock, store, write, read } = setup();
    const session = read(write((response) => store.write(response, SESSION)).split(";")[0] ?? "")!;
    expect(write((response) => store.renew(response, session))).toBe("");
    clock.now += 60_000;
    expect(write((response) => store.renew(response, session))).toContain("Max-Age=100");
  });
});
