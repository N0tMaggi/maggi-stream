import type { PlaybackRequest } from "@maggi-stream/core";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createFakeApi, type FakeApi } from "../../dev/fakeApi.ts";
import { FakePlayer } from "../../dev/fakePlayer.ts";
import { PlaybackController } from "./controller.ts";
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
  expect(controller.getSnapshot()).toMatchObject({ phase: "failed", error: "This format cannot be decoded." });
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
