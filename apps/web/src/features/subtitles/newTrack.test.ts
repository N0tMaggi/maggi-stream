import type { AudioTrack, MediaVersion, SubtitleTrack } from "@maggi-stream/core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { movedAudio, newSubtitle, RETRY_DELAYS_MS, waitForTrack } from "./newTrack.ts";
import { searchLanguage } from "./searchLanguage.ts";

const track = (index: number, language: string, change: Partial<SubtitleTrack> = {}): SubtitleTrack => ({
  index, language, label: `${language} - SUBRIP`, codec: "subrip", isDefault: false, isForced: false, isText: true, isExternal: true, ...change,
});

it("finds the new track even if it took over the number of another one", () => {
  const embedded = track(2, "eng", { isExternal: false });
  const before = [embedded, track(3, "ger")];
  expect(newSubtitle(before, [embedded, track(3, "fre"), track(4, "ger")], "fre")).toMatchObject({ index: 3, language: "fre" });
  expect(newSubtitle(before, before, "fre")).toBeNull();
});

it("finds a second track of the same kind and prefers the language that was asked for", () => {
  expect(newSubtitle([track(3, "ger")], [track(3, "ger"), track(4, "ger")], "ger")?.index).toBe(4);
  expect(newSubtitle([], [track(3, "eng"), track(4, "deu")], "ger")?.index).toBe(4);
});

it("follows an audio track to its new number", () => {
  const audio = (index: number) => ({ index }) as AudioTrack;
  expect(movedAudio([audio(1), audio(3)], [audio(1), audio(4)], 3)).toBe(4);
  expect(movedAudio([audio(1)], [audio(1)], null)).toBeUndefined();
});

it.each([
  ["fre", "ger", ["it"], "fre"],
  [null, "ger", ["it"], "ger"],
  [null, "off", ["sv", "de-AT", "en"], "ger"],
  ["xxx", null, ["sv"], "eng"],
])("searches in %j, %j or %j: %s", (last, preferred, browser, expected) => {
  expect(searchLanguage(last, preferred, browser)).toBe(expected);
});

describe("waitForTrack", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());
  const version = (subtitles: SubtitleTrack[]) => ({ subtitles }) as MediaVersion;
  const find = ({ subtitles }: MediaVersion) => subtitles[0] ?? null;

  it("asks again after failures and until the track is there", async () => {
    const load = vi.fn<() => Promise<MediaVersion>>()
      .mockRejectedValueOnce(new Error("busy")).mockResolvedValueOnce(version([])).mockResolvedValue(version([track(3, "ger")]));
    const found = waitForTrack(load, find, new AbortController().signal);
    await vi.runAllTimersAsync();
    expect((await found)?.track.index).toBe(3);
    expect(load).toHaveBeenCalledTimes(3);
  });

  it("gives up after a while and stops when asked to", async () => {
    const load = vi.fn(async () => version([]));
    const found = waitForTrack(load, find, new AbortController().signal);
    await vi.runAllTimersAsync();
    expect(await found).toBeNull();
    expect(load).toHaveBeenCalledTimes(RETRY_DELAYS_MS.length);

    const abort = new AbortController();
    const stopped = waitForTrack(load, find, abort.signal);
    abort.abort();
    expect(await stopped).toBeNull();
    expect(load).toHaveBeenCalledTimes(RETRY_DELAYS_MS.length);
  });
});
