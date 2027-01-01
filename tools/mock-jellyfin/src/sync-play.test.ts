import type { Server } from "node:http";
import type { AddressInfo } from "node:net";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ITEMS } from "./library.ts";
import { MediaStore } from "./media-store.ts";
import { createMockServer } from "./server.ts";
import { Viewer } from "./viewer.ts";
import type { ViewerOptions } from "./viewer.ts";

// These run in real time, which takes longer on a busy computer.
vi.setConfig({ testTimeout: 30_000 });

/** The clips need ffmpeg, and nothing here plays them. */
class NoMedia extends MediaStore {
  override size(): number {
    return 1_000_000;
  }
}

const FILM = ITEMS.find(({ type }) => type === "Movie")?.id ?? "";
const EPISODE = ITEMS.find(({ type }) => type === "Episode")?.id ?? "";

let server: Server;
let address = "";
let viewers: Viewer[] = [];

async function start(environment: Record<string, string> = {}): Promise<void> {
  server = createMockServer(new NoMedia("none"), environment);
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  address = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
}
async function stop(): Promise<void> {
  await Promise.all(viewers.map((viewer) => viewer.stop()));
  viewers = [];
  server.close();
  server.closeAllConnections();
}
beforeEach(() => start());
afterEach(stop);

async function viewer(user: string, device = user, options: Partial<ViewerOptions> = {}): Promise<Viewer> {
  const created = new Viewer({ server: address, user, password: user, device, loadSeconds: 0.05, seekSeconds: 0.05, ...options });
  viewers.push(created);
  await created.start();
  return created;
}

async function signIn(user: string, device = "raw") {
  const authorization = `MediaBrowser Client="Test", Device="${device}", DeviceId="${device}", Version="1"`;
  const response = await fetch(`${address}/Users/AuthenticateByName`, {
    method: "POST", headers: { Authorization: authorization }, body: JSON.stringify({ Username: user, Pw: user }),
  });
  const { AccessToken } = (await response.json()) as { AccessToken: string };
  const headers = { Authorization: `${authorization}, Token="${AccessToken}"`, "Content-Type": "application/json" };
  return {
    token: AccessToken,
    call: (method: string, path: string, body?: unknown): Promise<Response> =>
      fetch(address + path, { method, headers, ...(body !== undefined && { body: JSON.stringify(body) }) }),
  };
}

const control = (method: string, name: string, body?: unknown): Promise<Response> =>
  fetch(`${address}/__mock/${name}`, { method, ...(body !== undefined && { body: JSON.stringify(body) }) });

const isTogether = (one: Viewer, two: Viewer): boolean => {
  const [a, b] = [one.position, two.position];
  return a !== null && b !== null && a.isPlaying && b.isPlaying && Math.abs(a.seconds - b.seconds) < 0.1;
};

test("two viewers play in step, whatever their clocks say", async () => {
  await control("POST", "settings", { clockShiftMs: 7_000 });
  const ann = await viewer("demo", "a", { clockOffSeconds: 3600 });
  const ben = await viewer("guest", "b", { clockOffSeconds: -12.5, loadSeconds: 0.4 });
  expect(Math.round(ann.offsetMs / 100)).toBe(-35_930);
  await ann.create("Evening");
  await ben.join(ann.group?.GroupId ?? "");
  expect(ben.group?.Participants).toEqual(["demo", "guest"]);
  await ann.open(FILM, 5);
  await ann.until(() => ann.state === "Waiting" || ann.position !== null);
  await ann.until(() => ann.position?.isPlaying === true && ben.position?.isPlaying === true);
  expect(isTogether(ann, ben)).toBe(true);
  expect(ann.position?.seconds).toBeGreaterThanOrEqual(5);

  await ben.seek(20);
  await ann.until(() => isTogether(ann, ben) && (ann.position?.seconds ?? 0) >= 20);
  await ann.pause();
  await ben.until(() => ben.state === "Paused" && ann.state === "Paused");
  expect(ben.position?.seconds).toBe(ann.position?.seconds);
});

test("waits for somebody who runs out of data", async () => {
  const ann = await viewer("demo");
  const ben = await viewer("guest", "b", { stallAtSeconds: 1, stallSeconds: 0.5 });
  await ann.create("Evening");
  await ben.join(ann.group?.GroupId ?? "");
  await ann.open(FILM);
  await ann.until(() => ann.state === "Playing");
  await ann.until(() => ann.state === "Waiting");
  expect(ann.position?.isPlaying).toBe(false);
  await ann.until(() => ann.state === "Playing" && isTogether(ann, ben));
});

test("removes a member whose connection is lost, and lets it come back", async () => {
  const ann = await viewer("demo");
  const ben = await viewer("guest");
  await ann.create("Evening");
  await ben.join(ann.group?.GroupId ?? "");
  const count = async (): Promise<number> => ((await ann.groups())[0]?.Participants.length ?? 0);
  expect(await (await control("POST", "cut", { user: "guest" })).json()).toEqual({ cut: 1 });
  await expect.poll(count).toBe(1);
  await expect.poll(count, { timeout: 4000 }).toBe(2);
});

test("drops a member that gives no sign of life", async () => {
  await control("POST", "settings", { keepAliveSeconds: 1 });
  const ann = await viewer("demo");
  await ann.create("Evening");
  await new Promise((resolve) => setTimeout(resolve, 1500));
  expect(await ann.groups()).toHaveLength(1);
  await control("POST", "cut", { mode: "mute" });
  await control("POST", "settings", { refusesSockets: true });
  await expect.poll(() => ann.groups(), { timeout: 4000 }).toEqual([]);
});

test("a second device of the same user is a member of its own", async () => {
  const sofa = await viewer("demo", "sofa");
  const bed = await viewer("demo", "bed");
  await sofa.create("Evening");
  await bed.join(sofa.group?.GroupId ?? "");
  const groups = (await (await control("GET", "groups")).json()) as { Members: unknown[]; Participants: string[] }[];
  expect([groups[0]?.Members.length, groups[0]?.Participants]).toEqual([2, ["demo"]]);
});

test("plays the next episode at the end", async () => {
  const ann = await viewer("demo");
  await ann.create("Evening");
  await ann.open(EPISODE, 89);
  await ann.until(() => ann.position !== null);
  const first = ann.position?.title;
  await ann.until(() => ann.position?.title !== first && ann.position?.isPlaying === true);
});

test("asks for the right to create, join and see", async () => {
  const solo = await signIn("solo");
  const kid = await signIn("kid");
  const demo = await signIn("demo");
  const status = async (response: Promise<Response>): Promise<number> => (await response).status;
  expect(await status(solo.call("GET", "/SyncPlay/List"))).toBe(403);
  expect(await status(solo.call("POST", "/SyncPlay/New", { GroupName: "No" }))).toBe(403);
  expect(await status(kid.call("POST", "/SyncPlay/New", { GroupName: "No" }))).toBe(403);
  expect(await status(kid.call("GET", "/SyncPlay/List"))).toBe(200);
  expect(await status(demo.call("POST", "/SyncPlay/Pause"))).toBe(403);
  expect(await status(fetch(`${address}/SyncPlay/List`))).toBe(401);
  expect(await status(kid.call("GET", `/Items/${EPISODE}`))).toBe(404);
  expect(await status(kid.call("GET", `/Items/${FILM}`))).toBe(200);
});

test("says in a message that a group is gone or has titles somebody may not see", async () => {
  const ann = await viewer("demo");
  await ann.create("Evening");
  await ann.open(EPISODE);
  const id = ann.group?.GroupId ?? "";
  const problems: unknown[] = [];
  const kid = await viewer("kid", "kid", { onEvent: (event, { message, reason }) => event !== "clock" && problems.push(message ?? reason) });
  expect(await kid.groups()).toEqual([]);
  await kid.ask("Join", { GroupId: id });
  await kid.ask("Join", { GroupId: "0".repeat(32) });
  await kid.until(() => problems.includes("LibraryAccessDenied") && problems.includes("GroupDoesNotExist"));
});

test("checks the body like ASP.NET", async () => {
  const { call, token } = await signIn("demo");
  const created = await call("POST", "/SyncPlay/New", { groupname: " Evening " });
  expect(await created.json()).toMatchObject({ GroupName: "Evening", State: "Idle", Participants: ["demo"] });
  const status = async (path: string, body: unknown): Promise<number> => (await call("POST", `/SyncPlay/${path}`, body)).status;
  expect(await status("Seek", { PositionTicks: 1.5 })).toBe(400);
  expect(await status("Seek", { PositionTicks: "15" })).toBe(204);
  expect(await status("Ping", { Ping: 12.3 })).toBe(400);
  expect(await status("Join", { GroupId: "x" })).toBe(400);
  expect(await status("SetRepeatMode", { Mode: "repeatall" })).toBe(204);
  expect(await status("SetRepeatMode", { Mode: "Never" })).toBe(400);
  expect(await status("Ready", { When: "soon" })).toBe(400);
  expect(await status("New", { GroupName: "x".repeat(201) })).toBe(400);
  expect(await status("Nothing", {})).toBe(404);
  const plain = await fetch(`${address}/SyncPlay/Seek?ApiKey=${token}`, { method: "POST", body: "{}", headers: { "Content-Type": "text/plain" } });
  expect(plain.status).toBe(415);
});

test("behaves like an older version when asked to", async () => {
  await stop();
  await start({ MOCK_JELLYFIN_VERSION: "10.10" });
  const { call } = await signIn("demo");
  const created = await call("POST", "/SyncPlay/New", { GroupName: "Evening" });
  expect([created.status, await created.text()]).toEqual([204, ""]);
  const [group] = (await (await call("GET", "/SyncPlay/List")).json()) as { GroupId: string }[];
  expect((await call("GET", `/SyncPlay/${group?.GroupId}`)).status).toBe(404);
  expect(await (await fetch(`${address}/System/Info/Public`)).json()).toMatchObject({ Version: "10.10.7" });
});

test("starts a new group with the film that is running", async () => {
  const { call } = await signIn("demo");
  await call("POST", "/Sessions/Playing", { ItemId: FILM, PositionTicks: 50_000_000, NowPlayingQueue: [{ Id: FILM }] });
  await call("POST", "/SyncPlay/New", { GroupName: "Evening" });
  expect(await (await control("GET", "groups")).json()).toMatchObject([{ State: { name: "Waiting", resumes: true }, PositionTicks: 50_000_000, PlayingItemIndex: 0 }]);
});

test("keeps the order of delayed messages and writes down everything but tokens", async () => {
  await control("POST", "settings", { messageDelayMs: 20, messageJitterMs: 200 });
  const { call, token } = await signIn("demo");
  const received: unknown[] = [];
  const socket = new WebSocket(`${address.replace("http", "ws")}/socket?api_key=${token}`);
  socket.addEventListener("message", ({ data }) => received.push((JSON.parse(String(data)) as { Data: unknown }).Data));
  await expect.poll(() => received.length).toBe(1);
  await call("POST", "/SyncPlay/New", { GroupName: "Evening" });
  await call("POST", "/SyncPlay/SetNewQueue", { PlayingQueue: [FILM] });
  for (const position of [1, 2, 3, 4, 5]) await call("POST", "/SyncPlay/Seek", { PositionTicks: position });

  const text = await (await control("GET", "log")).text();
  const entries = JSON.parse(text) as { number: number; kind: string; path?: string; data?: unknown }[];
  const sent = entries.filter(({ kind }) => kind === "message").map(({ data }) => data);
  expect(sent.length).toBe(14);
  await expect.poll(() => received.length, { timeout: 4000 }).toBe(sent.length);
  expect(received).toEqual(sent);
  expect(entries.some(({ path }) => path === "/SyncPlay/SetNewQueue")).toBe(true);
  expect(text).not.toContain(token);
  const last = entries.at(-1)?.number ?? 0;
  expect(await (await control("GET", `log?after=${last - 1}`)).json()).toHaveLength(1);
  socket.close();
});

test("refuses settings that do not exist", async () => {
  expect((await control("POST", "settings", { clockShift: 1 })).status).toBe(400);
  expect((await control("POST", "settings", { requestDelayMs: "1" })).status).toBe(400);
  expect((await control("POST", "settings", { version: "9" })).status).toBe(400);
  expect((await control("POST", "cut", { mode: "gently" })).status).toBe(400);
});

test("opens web sockets only with a token", async () => {
  const fails = (query: string): Promise<boolean> => new Promise((resolve) => {
    const socket = new WebSocket(`${address.replace("http", "ws")}/socket${query}`);
    socket.addEventListener("message", ({ data }) => {
      expect(JSON.parse(String(data))).toMatchObject({ MessageType: "ForceKeepAlive", Data: 60 });
      socket.close();
      resolve(false);
    });
    socket.addEventListener("error", () => resolve(true));
  });
  const { token } = await signIn("demo");
  expect([await fails(""), await fails("?api_key=wrong"), await fails(`?api_key=${token}`), await fails(`?ApiKey=${token}`)]).toEqual([true, true, false, false]);
});
