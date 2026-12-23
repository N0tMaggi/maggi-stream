import { describe, expect, it, vi } from "vitest";
import { AccessChecker } from "../src/proxy/access.ts";

const session = { token: "a", deviceId: "d", expiresAt: 0 };

function setup(status = 200) {
  let time = 0;
  const json = vi.fn(async () => ({ status, body: null }));
  return { json, access: new AccessChecker({ jellyfin: { json }, now: () => time }), advance: (ms: number) => { time += ms; } };
}

describe("AccessChecker", () => {
  it("asks once for parallel and repeated requests", async () => {
    const { json, access } = setup();
    await Promise.all([access.assert(session, "ip"), access.assert(session, "ip")]);
    await access.assert(session, "ip");
    expect(json).toHaveBeenCalledTimes(1);
  });

  it("asks again after a while and after signing out", async () => {
    const { json, access, advance } = setup();
    await access.assert(session, "ip");
    advance(60_000);
    await access.assert(session, "ip");
    access.forget(session);
    await access.assert(session, "ip");
    expect(json).toHaveBeenCalledTimes(3);
  });

  it("keeps sessions and items apart", async () => {
    const { json, access } = setup();
    await access.assert(session, "ip", "one");
    await access.assert(session, "ip", "two");
    await access.assert({ ...session, token: "b" }, "ip", "one");
    expect(json).toHaveBeenCalledTimes(3);
  });

  it("does not remember refusals", async () => {
    const { json, access } = setup(401);
    await expect(access.assert(session, "ip")).rejects.toMatchObject({ status: 401 });
    await expect(access.assert(session, "ip")).rejects.toMatchObject({ status: 401 });
    expect(json).toHaveBeenCalledTimes(2);
  });
});
