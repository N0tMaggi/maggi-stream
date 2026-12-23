import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { afterEach, expect, it } from "vitest";
import { JellyfinClient, readText } from "../src/jellyfin.ts";

let stop: () => void = () => undefined;
afterEach(() => stop());

async function connect(delays: { headers: number; body: number }): Promise<JellyfinClient> {
  const server = createServer((_request, response) => {
    setTimeout(() => {
      response.write("start");
      setTimeout(() => response.end("end"), delays.body);
    }, delays.headers);
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const client = new JellyfinClient(new URL(`http://127.0.0.1:${(server.address() as AddressInfo).port}`));
  stop = () => { client.close(); server.close(); server.closeAllConnections(); };
  return client;
}

const REQUEST = { method: "GET", path: "/", auth: { deviceId: "device" } };

it("gives up when the answer does not start in time", async () => {
  const client = await connect({ headers: 2000, body: 0 });
  await expect(client.open({ ...REQUEST, timeoutMs: 50 })).rejects.toMatchObject({ status: 504, code: "unreachable" });
});

it("gives up when a started answer stalls", async () => {
  const client = await connect({ headers: 0, body: 2000 });
  const response = await client.open({ ...REQUEST, idleTimeoutMs: 50 });
  await expect(readText(response)).rejects.toMatchObject({ status: 502 });
});

it("waits for slow answers within the limits", async () => {
  const client = await connect({ headers: 60, body: 60 });
  expect(await readText(await client.open({ ...REQUEST, timeoutMs: 1000, idleTimeoutMs: 1000 }))).toBe("startend");
});
