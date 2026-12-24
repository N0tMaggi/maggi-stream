import type { AudioTrack, PlaybackSource } from "./media.ts";

/** Languages in which subtitles can be made from the sound, and in which they are understood. */
export const CAPTION_LANGUAGES = ["de", "en"] as const;
export type CaptionLanguage = (typeof CAPTION_LANGUAGES)[number];

/** `working` while there is nothing yet for the part on screen, `failed` when no more will come. */
export type CaptionEvent = "working" | "ready" | "failed";

const SPOKEN: Readonly<Record<string, CaptionLanguage>> = { de: "de", deu: "de", ger: "de", en: "en", eng: "en" };
const UNKNOWN: ReadonlySet<string> = new Set(["", "und", "mis", "mul"]);

/** What is spoken in a track: `null` when nobody has written it down, `other` when it is not understood. */
export function spokenLanguage({ language }: Pick<AudioTrack, "language">): CaptionLanguage | "other" | null {
  const code = (language ?? "").trim().toLowerCase().split("-")[0] ?? "";
  return SPOKEN[code] ?? (UNKNOWN.has(code) ? null : "other");
}

/** The audio track to listen to, `null` when subtitles cannot be made from it. */
export function captionTrack({ version, audioIndex }: PlaybackSource): AudioTrack | null {
  const inFile = version.audio.filter(({ isExternal }) => !isExternal);
  const track = audioIndex === null ? (inFile.find(({ isDefault }) => isDefault) ?? inFile[0]) : inFile.find(({ index }) => index === audioIndex);
  return track && spokenLanguage(track) !== "other" ? track : null;
}
