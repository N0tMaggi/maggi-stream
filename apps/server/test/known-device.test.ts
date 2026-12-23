import type { IncomingMessage, ServerResponse } from "node:http";
import { expect, it } from "vitest";
import { KnownDevice } from "../src/session/known-device.ts";

it("recognises a browser only for its own account and until it expires", () => {
  let time = 0;
  const devices = new KnownDevice({ secret: "s".repeat(32), insecureCookie: false, now: () => time });
  let cookie = "";
  devices.remember({ appendHeader: (_name: string, value: string) => { cookie = value; } } as unknown as ServerResponse, "demo");
  const request = { headers: { cookie: cookie.split(";")[0] } } as IncomingMessage;
  expect(devices.idFor(request, "demo")).toMatch(/^[\w-]{36}$/);
  expect(devices.idFor(request, "other")).toBeNull();
  time = 181 * 24 * 60 * 60 * 1000;
  expect(devices.idFor(request, "demo")).toBeNull();
});
