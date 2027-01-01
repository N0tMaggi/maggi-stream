import type { PlaybackSource } from "@maggi-stream/core";
import { clearMocks, mockConvertFileSrc, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { installFullscreen } from "../src/fullscreen.ts";
import { LatestSender } from "../src/latest.ts";
import { MpvPlayer } from "../src/mpvPlayer.ts";
import { createDesktopPlatform } from "../src/platform.ts";
import { toMpvSource } from "../src/source.ts";
import { loadTogether } from "../src/together.ts";
import { TauriTransport } from "../src/transport.ts";
import { updates } from "../src/updates.ts";
import { createWindowControls } from "../src/windowControls.ts";

afterEach(clearMocks);

vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });

const track = (index: number, isExternal = false) => ({
  index, isExternal, label: "", language: null, codec: "", channels: null, isDefault: false, isForced: false, isText: true,
});

const source = (change: Partial<PlaybackSource> = {}): PlaybackSource => ({
  itemId: "i", versionId: "v", playSessionId: "p", method: "direct", protocol: "file", url: "http://media.localhost/Videos/i/stream",
  startSeconds: 5, durationSeconds: 60, audioIndex: 2, subtitleIndex: null, subtitleUrl: null,
  version: {
    id: "v", name: "", container: "mkv", sizeBytes: null, bitrate: null, video: null,
    audio: [track(1), track(2)], subtitles: [track(3, true), track(4), track(5)],
  },
  ...change,
});

test("tracks are counted per type and without separate files", () => {
  expect(toMpvSource(source())).toMatchObject({ audio: 1, subtitles: { type: "off" } });
  expect(toMpvSource(source({ subtitleIndex: 5 })).subtitles).toEqual({ type: "embedded", position: 1 });
  expect(toMpvSource(source({ subtitleIndex: 3, subtitleUrl: "u" })).subtitles).toEqual({ type: "external", url: "u" });
  expect(toMpvSource(source({ method: "transcode" })).audio).toBeNull();
});

test("only an unchanged file may come from this computer", () => {
  expect(toMpvSource(source())).toMatchObject({ itemId: "i", original: { versionId: "v", sizeBytes: null } });
  expect(toMpvSource(source({ method: "transcode" })).original).toBeNull();
  expect(toMpvSource(source({ method: "remux" })).original).toBeNull();
});

test("the transport passes requests to Rust and restores error codes", async () => {
  const calls: unknown[] = [];
  mockIPC((command, args) => {
    calls.push([command, args]);
    if (command === "sign_out") throw { code: "unreachable", message: "Offline" };
    return null;
  });
  mockConvertFileSrc("windows");
  const transport = new TauriTransport();
  await expect(transport.request("GET", "/Items", { query: { Limit: 3, Genres: undefined } })).resolves.toBeUndefined();
  expect(calls).toEqual([["jellyfin_request", { method: "GET", path: "/Items", query: { Limit: "3" }, body: undefined }]]);
  await expect(transport.logout()).rejects.toMatchObject({ name: "ApiError", code: "unreachable", message: "Offline" });
  expect(transport.url("/Items/1/Images/Primary", { Tag: "a b" })).toBe("http://media.localhost/Items/1/Images/Primary?Tag=a+b");
  mockConvertFileSrc("linux");
  expect(transport.url("/Items/1")).toBe("media://localhost/Items/1");
});

test("only the newest value is sent while another one is on its way", async () => {
  const sent: number[] = [];
  const sender = new LatestSender<number>(async (value) => {
    sent.push(value);
    await Promise.resolve();
  });
  [1, 2, 3, 4].forEach((value) => sender.push(value));
  await vi.waitFor(() => expect(sent).toEqual([1, 4]));
});

test("a player closed while starting does not stay behind", async () => {
  const commands: string[] = [];
  mockIPC((command) => {
    commands.push(command);
    return command === "player_open" ? 7 : null;
  });
  const player = new MpvPlayer();
  const mounted = player.mount(document.createElement("div"));
  await player.destroy();
  await mounted;
  expect(commands.filter((command) => command.startsWith("player_open") || command === "player_close"))
    .toEqual(["player_open", "player_close"]);
});

test("a missing mpv has a code of its own", async () => {
  mockIPC((command) => {
    if (command === "player_open") throw { code: "mpv-missing", message: "x" };
    return null;
  });
  const mounted = new MpvPlayer().mount(document.createElement("div"));
  await expect(mounted).rejects.toMatchObject({ name: "PlayerStartError", problem: "mpv-missing" });
});

test("full screen maps to the window", async () => {
  const states: unknown[] = [];
  mockIPC((command, args) => void states.push((args as { fullscreen: boolean }).fullscreen));
  installFullscreen();
  const changed = vi.fn();
  document.addEventListener("fullscreenchange", changed);
  await document.documentElement.requestFullscreen();
  expect(document.fullscreenElement).toBe(document.documentElement);
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
  await vi.waitFor(() => expect(document.fullscreenElement).toBeNull());
  expect(states).toEqual([true, false]);
  expect(changed).toHaveBeenCalledTimes(2);
});

test("window buttons follow the state of the window", async () => {
  let maximized = false;
  const actions: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "window_maximized") return maximized;
    actions.push((args as { action: string }).action);
    return null;
  });
  const controls = createWindowControls();
  const changed = vi.fn();
  controls.subscribe(changed);
  controls.startDrag();
  controls.toggleMaximize();
  maximized = true;
  window.dispatchEvent(new Event("resize"));
  await vi.waitFor(() => expect(changed).toHaveBeenCalledOnce());
  expect(controls.isMaximized()).toBe(true);
  expect(actions).toEqual(["drag", "toggleMaximize"]);
});

test("on Linux a window is only dragged once the pointer moves", () => {
  const actions: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "window_action") actions.push((args as { action: string }).action);
    return false;
  });
  const userAgent = vi.spyOn(navigator, "userAgent", "get").mockReturnValue("X11; Linux x86_64");
  const controls = createWindowControls();
  userAgent.mockRestore();
  const move = () => window.dispatchEvent(Object.defineProperty(new MouseEvent("mousemove"), "movementX", { value: 1 }));
  controls.startDrag();
  window.dispatchEvent(new MouseEvent("mouseup"));
  move();
  expect(actions).toEqual([]);
  controls.startDrag();
  move();
  move();
  expect(actions).toEqual(["drag"]);
});

test("a refused address keeps its code and the address it is about", async () => {
  mockIPC((command) => {
    if (command === "connect_server") throw { code: "address-redirected", message: "x", detail: "https://jellyfin.example.com" };
    return null;
  });
  const { serverAddress } = await createDesktopPlatform();
  await expect(serverAddress?.set("jellyfin.example.com")).rejects.toMatchObject({
    name: "AddressError", problem: "redirected", address: "https://jellyfin.example.com",
  });
});

test("the check after the start keeps failures to itself, the one by hand does not", async () => {
  const calls: unknown[] = [];
  mockIPC((command, args) => {
    calls.push([command, args]);
    throw { code: "unknown", message: "Offline" };
  });
  await expect(updates.refresh()).resolves.toBeNull();
  await expect(updates.check()).rejects.toMatchObject({ code: "unknown" });
  expect(calls).toEqual([["check_for_update", { manual: false }], ["check_for_update", { manual: true }]]);
  expect(updates.installed).toMatch(/^\d+\.\d+\.\d+$/);
});

test("an update reports its progress and why it failed", async () => {
  const calls: string[] = [];
  mockIPC((command, args) => {
    calls.push(command);
    if (command === "install_update") throw { code: "update-setup", message: "x" };
    if (command !== "download_update") return null;
    const { percent } = args as { percent: { onmessage(value: number): void } };
    percent.onmessage(7);
    return null;
  });
  const percents: number[] = [];
  await updates.download((percent) => percents.push(percent));
  expect(percents).toEqual([7]);
  await expect(updates.install()).rejects.toMatchObject({ name: "UpdateError", problem: "setup" });
  expect(calls).toEqual(["download_update", "install_update"]);
});

test("media keys reach the page, and a new player hears what is playing", async () => {
  const shown: unknown[] = [];
  let events: { onmessage(event: unknown): void } | undefined;
  mockIPC((command, args) => {
    if (command === "player_media") shown.push(args);
    if (command !== "player_open") return null;
    events = (args as { events: typeof events }).events;
    return 7;
  });
  const player = new MpvPlayer();
  const keys: string[] = [];
  player.setMedia({ title: "Film", subtitle: "", next: false }, (key) => keys.push(key));
  expect(shown).toEqual([]);
  await player.mount(document.createElement("div"));
  expect(shown).toEqual([{ id: 7, title: "Film", subtitle: "", next: false }]);
  events?.onmessage({ type: "key", key: "pause" });
  expect(keys).toEqual(["pause"]);
});

test("the film gets its own window, also after mpv has started again", async () => {
  const calls: unknown[] = [];
  let events: { onmessage(event: unknown): void } | undefined;
  let id = 0;
  mockIPC((command, args) => {
    if (command === "player_pop_out") calls.push(args);
    if (command !== "player_open") return null;
    events = (args as { events: typeof events }).events;
    return ++id;
  });
  const player = new MpvPlayer();
  await player.mount(document.createElement("div"));
  const done: unknown[] = [];
  const onEvent = (event: unknown) => done.push(event);
  player.setPopOut?.(false, onEvent);
  expect(calls).toEqual([]);
  player.setPopOut?.(true, onEvent);
  expect(calls).toEqual([{ id: 1, open: true }]);
  events?.onmessage({ type: "popOut", event: { type: "skip", seconds: 10 } });
  expect(done).toEqual([{ type: "skip", seconds: 10 }]);

  events?.onmessage({ type: "closed" });
  await player.load(source());
  expect(calls).toEqual([{ id: 1, open: true }, { id: 2, open: true }]);
});

test("a group reaches the page with its events, and problems keep their code", async () => {
  const calls: unknown[] = [];
  const outside = { group: null, state: "idle", connected: false, following: false, itemId: null, hasNext: false, hasPrevious: false };
  const group = { id: "g", name: "Evening", participants: ["a"] };
  let events: { onmessage(event: unknown): void } | undefined;
  mockIPC((command, args) => {
    if (command === "together_events") {
      events = (args as { events: typeof events }).events;
      return outside;
    }
    calls.push([command, args]);
    if (command === "together_groups") return [group];
    if (command === "join_group") throw { code: "together-group-gone", message: "x" };
    if (command === "create_group") throw { code: "strange", message: "x" };
    if (command === "group_request") throw new Error("gone");
    return null;
  });
  const together = await loadTogether();
  expect(together.getStatus()).toEqual(outside);
  const heard: unknown[] = [];
  const stop = together.subscribe((event) => heard.push(event));
  const status = { ...outside, group, connected: true };
  events?.onmessage({ type: "status", status });
  expect(together.getStatus()).toEqual(status);
  stop();
  events?.onmessage({ type: "stop" });
  expect(heard).toEqual([{ type: "status", status }]);

  await expect(together.groups()).resolves.toEqual([group]);
  await expect(together.join("g")).rejects.toMatchObject({ name: "TogetherError", problem: "group-gone" });
  await expect(together.create("x")).rejects.toMatchObject({ problem: "unknown" });
  together.request({ type: "seek", seconds: 5 });
  together.giveUp();
  together.leave();
  expect(calls.slice(-3)).toEqual([["group_request", { request: { type: "seek", seconds: 5 } }], ["give_up_title", {}], ["leave_group", {}]]);
});

test("the group from before a reload is there at once, and a faster event wins", async () => {
  const status = (name: string) => ({ group: { id: "g", name, participants: [] }, state: "playing" });
  mockIPC(() => status("before"));
  expect((await loadTogether()).getStatus()).toEqual(status("before"));
  mockIPC((_command, args) => {
    (args as { events: { onmessage(event: unknown): void } }).events.onmessage({ type: "status", status: status("newer") });
    return status("before");
  });
  expect((await loadTogether()).getStatus()).toEqual(status("newer"));
});
