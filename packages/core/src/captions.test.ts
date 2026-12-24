import { expect, test } from "vitest";
import { captionTrack, spokenLanguage, type AudioTrack, type PlaybackSource } from "./index.ts";

const track = (index: number, language: string | null, change: Partial<AudioTrack> = {}): AudioTrack => ({
  index, language, label: "", codec: "", channels: 2, isDefault: false, isExternal: false, ...change,
});

const source = (audioIndex: number | null, audio: AudioTrack[]) => ({ audioIndex, version: { audio } }) as unknown as PlaybackSource;

test("knows the codes files use for German and English", () => {
  expect(["ger", "deu", "DE", "de-AT"].map((language) => spokenLanguage({ language }))).toEqual(["de", "de", "de", "de"]);
  expect(["eng", "en", "en-US"].map((language) => spokenLanguage({ language }))).toEqual(["en", "en", "en"]);
  expect([null, "", "und"].map((language) => spokenLanguage({ language }))).toEqual([null, null, null]);
  expect(spokenLanguage({ language: "jpn" })).toBe("other");
});

test("listens to the chosen track inside the file, in a language that is understood", () => {
  const audio = [track(1, "jpn"), track(2, "ger", { isDefault: true }), track(3, "eng", { isExternal: true }), track(4, null)];
  expect(captionTrack(source(1, audio))).toBeNull();
  expect(captionTrack(source(2, audio))?.index).toBe(2);
  expect(captionTrack(source(3, audio))).toBeNull();
  expect(captionTrack(source(4, audio))?.index).toBe(4);
  expect(captionTrack(source(null, audio))?.index).toBe(2);
  expect(captionTrack(source(null, []))).toBeNull();
});
