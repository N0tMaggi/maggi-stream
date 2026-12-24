import type { CaptionEvent, PlaybackSource } from "@maggi-stream/core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { loadCaptionModel, toCaptionFilm } from "../src/captions.ts";
import { MpvPlayer } from "../src/mpvPlayer.ts";

afterEach(clearMocks);

vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });

const audio = (index: number, language: string | null, channels: number, isExternal = false) => ({
  index, language, channels, isExternal, label: "", codec: "", isDefault: false,
});

const source = (itemId: string, change: Partial<PlaybackSource> = {}): PlaybackSource => ({
  itemId, versionId: "v", playSessionId: "p", method: "direct", protocol: "file", url: "http://media.localhost/Videos/i/stream",
  startSeconds: 5, durationSeconds: 60, audioIndex: 3, subtitleIndex: null, subtitleUrl: null,
  version: {
    id: "v", name: "", container: "mkv", sizeBytes: null, bitrate: null, video: null,
    audio: [audio(1, "eng", 2, true), audio(2, "ger", 2), audio(3, "eng", 6), audio(4, "jpn", 2)], subtitles: [],
  },
  ...change,
});

test("describes the track to listen to", () => {
  expect(toCaptionFilm(source("i"), "de")).toEqual({
    itemId: "i", versionId: "v", audio: 1, center: true, spoken: "en", language: "de", durationSeconds: 60,
  });
  expect(toCaptionFilm(source("i", { audioIndex: 2 }), "de")).toMatchObject({ audio: 0, center: false, spoken: "de" });
  expect(toCaptionFilm(source("i", { audioIndex: 1 }), "de")).toBeNull();
  expect(toCaptionFilm(source("i", { audioIndex: 4 }), "de")).toBeNull();
});

test("subtitles belong to one film and survive a change of quality", async () => {
  const calls: string[] = [];
  const channels: { onmessage(event: CaptionEvent): void }[] = [];
  mockIPC((command, args) => {
    const { film, source, events } = args as { film?: { itemId: string }; source?: { url: string }; events: (typeof channels)[number] };
    if (command === "player_captions") {
      calls.push(film ? `captions ${film.itemId}` : "stop");
      if (film) channels.push(events);
    }
    if (command === "player_load") calls.push(`load ${source?.url}`);
    return command === "player_open" ? 7 : null;
  });
  const player = new MpvPlayer();
  const seen: CaptionEvent[] = [];
  await player.mount(document.createElement("div"));
  player.setCaptions("de", (event) => seen.push(event));
  await player.load(source("one", { url: "1" }));
  await vi.waitFor(() => expect(calls).toEqual(["load 1", "captions one"]));

  await player.load(source("one", { url: "1-small", method: "transcode" }));
  await player.load(source("two", { url: "2" }));
  await vi.waitFor(() => expect(calls.slice(2)).toEqual(["load 1-small", "stop", "load 2", "captions two"]));

  channels[0]?.onmessage("failed");
  channels[1]?.onmessage("ready");
  expect(seen).toEqual(["ready"]);

  player.setCaptions(null, () => undefined);
  await vi.waitFor(() => expect(calls.at(-1)).toBe("stop"));
});

test("says when subtitles cannot be made", async () => {
  mockIPC((command) => {
    if (command === "player_captions") throw { code: "unknown", message: "" };
    return command === "player_open" ? 7 : null;
  });
  const player = new MpvPlayer();
  const seen: CaptionEvent[] = [];
  await player.mount(document.createElement("div"));
  await player.load(source("one"));
  player.setCaptions("en", (event) => seen.push(event));
  await vi.waitFor(() => expect(seen).toEqual(["failed"]));
});

test("the model is only offered where it runs, and its errors have codes", async () => {
  mockIPC(() => null);
  expect(await loadCaptionModel()).toBeNull();
  mockIPC((command) => {
    if (command === "download_caption_model") throw { code: "captions-disk", message: "" };
    return { installed: true, bytes: 5 };
  });
  const model = await loadCaptionModel();
  expect(model?.bytes).toBe(5);
  expect(await model?.isInstalled()).toBe(true);
  await expect(model?.download(() => undefined)).rejects.toMatchObject({ problem: "disk" });
});
