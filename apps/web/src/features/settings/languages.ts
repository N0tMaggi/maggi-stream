export interface TrackLanguage {
  /** ISO 639-2/B, the form Jellyfin uses for tracks. */
  code: string;
  aliases: readonly string[];
}

export const LANGUAGES: readonly TrackLanguage[] = [
  { code: "eng", aliases: ["en"] },
  { code: "ger", aliases: ["deu", "de"] },
  { code: "fre", aliases: ["fra", "fr"] },
  { code: "spa", aliases: ["es"] },
  { code: "ita", aliases: ["it"] },
  { code: "por", aliases: ["pt"] },
  { code: "dut", aliases: ["nld", "nl"] },
  { code: "pol", aliases: ["pl"] },
  { code: "tur", aliases: ["tr"] },
  { code: "rus", aliases: ["ru"] },
  { code: "ukr", aliases: ["uk"] },
  { code: "ara", aliases: ["ar"] },
  { code: "jpn", aliases: ["ja"] },
  { code: "kor", aliases: ["ko"] },
  { code: "chi", aliases: ["zho", "zh"] },
];

/** Compares a preferred code with the language tag of a track (`de`, `deu`, `de-DE`). */
export function matchesLanguage(preferred: string, track: string | null): boolean {
  if (!track) return false;
  const tag = track.toLowerCase().split("-")[0] ?? "";
  if (tag === preferred) return true;
  return LANGUAGES.find((language) => language.code === preferred)?.aliases.includes(tag) ?? false;
}
