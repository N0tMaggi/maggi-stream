import type { PlaybackRequest } from "@maggi-stream/core";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createFakeApi, type FakeApi } from "../../dev/fakeApi.ts";
import { FakePlayer } from "../../dev/fakePlayer.ts";
import { FakeTogether } from "../../dev/fakeTogether.ts";
import { isRunning, PlaybackController } from "./controller.ts";
import { REPORT_INTERVAL_MS } from "./reporter.ts";

const REQUEST: PlaybackRequest = { itemId: "movie-1", startSeconds: 60 };
let api: FakeApi;
let player: FakePlayer;
let controller: PlaybackController;

/** Lets a few requests of the in-memory server finish. */
const settle = () => vi.advanceTimersByTimeAsync(20);
const kinds = () => api.reports.map(({ kind }) => kind);

async function open() {
  void controller.open(REQUEST);
  await settle();
}

beforeEach(async () => {
  vi.useFakeTimers();
  api = createFakeApi({ signedIn: true });
  player = new FakePlayer();
  await player.mount(document.createElement("div"));
  controller = new PlaybackController(api, player);
});

afterEach(() => {
  controller.destroy();
  void player.destroy();
  vi.useRealTimers();
});

it("reports start, progress every ten seconds, pause and seek", async () => {
  await open();
  expect(kinds()).toEqual(["start"]);
  expect(api.reports[0]?.progress).toMatchObject({ positionSeconds: 60, paused: false });

  await vi.advanceTimersByTimeAsync(REPORT_INTERVAL_MS);
  expect(kinds()).toEqual(["start", "progress"]);
  expect(api.reports[1]?.progress.positionSeconds).toBeCloseTo(70, 0);

  controller.togglePlay();
  await settle();
  expect(api.reports.at(-1)?.progress.paused).toBe(true);

  controller.seek(500);
  await settle();
  expect(api.reports.at(-1)).toMatchObject({ kind: "progress", progress: { positionSeconds: 500 } });
});

it("reports the stop once when the page is closed", async () => {
  await open();
  window.dispatchEvent(new Event("pagehide"));
  controller.destroy();
  await settle();
  expect(kinds()).toEqual(["start", "stopped"]);
});

it("reports the full length at the end", async () => {
  await open();
  controller.seek(2699.9);
  await vi.advanceTimersByTimeAsync(1000);
  expect(api.reports.at(-1)).toMatchObject({ kind: "stopped", progress: { positionSeconds: 2700 } });
});

it("falls back to transcoding once and keeps the position", async () => {
  player.failures = 1;
  await open();
  expect(player.loaded.map(({ method }) => method)).toEqual(["direct", "transcode"]);
  expect(player.loaded[1]?.startSeconds).toBe(60);
  expect(controller.getSnapshot()).toMatchObject({ phase: "ready", fallback: true });
  // The limit is internal and must not show up as the viewer's choice.
  expect(controller.maxBitrate).toBeNull();
});

it("shows the error when transcoding fails as well", async () => {
  player.failures = 2;
  await open();
  expect(player.loaded).toHaveLength(2);
  expect(controller.getSnapshot()).toMatchObject({ phase: "failed", error: "not-decodable" });
  expect(kinds()).toEqual([]);
});

it("continues at the same position with another track", async () => {
  await open();
  controller.seek(300);
  void controller.change({ audioIndex: 2 });
  await settle();
  expect(player.loaded.at(-1)).toMatchObject({ audioIndex: 2, startSeconds: 300 });
  expect(kinds()).toEqual(["start", "progress", "stopped", "start"]);
});

it("ignores the answer of an outdated request", async () => {
  void controller.open(REQUEST);
  void controller.open({ itemId: "movie-2" });
  await settle();
  expect(player.loaded.map(({ itemId }) => itemId)).toEqual(["movie-2"]);
});

async function openInGroup() {
  const together = new FakeTogether();
  together.watch(player);
  controller.destroy();
  controller = new PlaybackController(api, player, together);
  await open();
  void together.create("Film night");
  await settle();
  const moved = [vi.spyOn(player, "play"), vi.spyOn(player, "pause"), vi.spyOn(player, "seek")];
  return { together, moved };
}

it("only asks the group, which then moves the film", async () => {
  const { together, moved } = await openInGroup();
  const apply = vi.spyOn(together, "request").mockImplementation(() => undefined);
  controller.togglePlay();
  controller.seek(500);
  expect(controller.ask({ type: "next" })).toBe(true);
  expect(apply.mock.calls.map(([request]) => request)).toEqual([{ type: "pause" }, { type: "seek", seconds: 500 }, { type: "next" }]);
  moved.forEach((method) => expect(method).not.toHaveBeenCalled());
  // The state of the group counts, not that of the film.
  together.friend.does({ type: "pause" });
  await player.play();
  controller.togglePlay();
  expect(apply).toHaveBeenLastCalledWith({ type: "play" });
});

it("adds up jumps that follow each other and sends only the last one", async () => {
  const { together } = await openInGroup();
  const request = vi.spyOn(together, "request").mockImplementation(() => undefined);
  controller.seek(100);
  controller.skip(10);
  controller.skip(10);
  expect(controller.getSnapshot().seekingTo).toBe(120);
  await vi.advanceTimersByTimeAsync(450);
  expect(request.mock.calls).toEqual([[{ type: "seek", seconds: 100 }], [{ type: "seek", seconds: 120 }]]);
  together.friend.does({ type: "seek", seconds: 120 });
  expect(controller.getSnapshot().seekingTo).toBeNull();
});

it("shows the real position again when the group does not jump", async () => {
  const { together } = await openInGroup();
  vi.spyOn(together, "request").mockImplementation(() => undefined);
  controller.seek(900);
  await vi.advanceTimersByTimeAsync(5100);
  expect(controller.getSnapshot().seekingTo).toBeNull();
});

it("moves the film itself after leaving and while the group runs without it", async () => {
  const { together } = await openInGroup();
  together.leave();
  controller.togglePlay();
  controller.seek(700);
  expect(player.getState()).toMatchObject({ status: "paused", positionSeconds: 700 });
  expect(controller.ask({ type: "next" })).toBe(false);
  expect(together.requests).toEqual([]);
});

it("does not force the start while the group only waits for a moment", async () => {
  const { together } = await openInGroup();
  const request = vi.spyOn(together, "request").mockImplementation(() => undefined);
  together.friend.waits();
  expect(isRunning(controller.getSnapshot())).toBe(true);
  controller.togglePlay();
  expect(request).toHaveBeenLastCalledWith({ type: "pause" });

  together.friend.does({ type: "play" });
  together.friend.waits();
  await vi.advanceTimersByTimeAsync(850);
  // Now there is a message, and the button means "start anyway".
  expect(controller.getSnapshot().waiting).toBe(true);
  controller.setRunning(false);
  expect(request).toHaveBeenLastCalledWith({ type: "pause" });
  controller.togglePlay();
  expect(request).toHaveBeenLastCalledWith({ type: "play" });
  together.friend.does({ type: "play" });
  expect(controller.getSnapshot().waiting).toBe(false);
});

it("still shows a pause as a pause while the group waits", async () => {
  const { together } = await openInGroup();
  together.friend.does({ type: "pause" });
  together.friend.waits();
  expect(isRunning(controller.getSnapshot())).toBe(false);
});

it("plays again after the end, and only unpauses a group that is paused", async () => {
  const { together } = await openInGroup();
  const end = async () => {
    await player.play();
    await player.seek(2699.9);
    await vi.advanceTimersByTimeAsync(1000);
    expect(player.getState().status).toBe("ended");
  };
  await end();
  controller.togglePlay();
  expect(together.requests).toEqual([{ type: "seek", seconds: 0 }]);
  together.friend.does({ type: "pause" });
  await end();
  controller.togglePlay();
  expect(together.requests.slice(1)).toEqual([{ type: "seek", seconds: 0 }, { type: "play" }]);
});

it("goes back to the normal speed in a group", async () => {
  const together = new FakeTogether();
  together.watch(player);
  controller.destroy();
  controller = new PlaybackController(api, player, together);
  await open();
  player.setRate(1.5);
  void together.create("Film night");
  await settle();
  expect(player.getState().rate).toBe(1);
});

it("tells the group when the server has nothing to play", async () => {
  const { together } = await openInGroup();
  const giveUp = vi.spyOn(together, "giveUp");
  vi.spyOn(api, "playback").mockRejectedValue(new Error("gone"));
  await controller.open({ itemId: "movie-2" });
  expect(controller.getSnapshot().phase).toBe("failed");
  expect(giveUp).toHaveBeenCalledOnce();
});
