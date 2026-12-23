export interface Language {
  /** ISO 639-2/B, the form Jellyfin uses for tracks. */
  code: string;
  label: string;
  aliases: readonly string[];
}

export const LANGUAGES: readonly Language[] = [
  { code: "eng", label: "English", aliases: ["en"] },
  { code: "ger", label: "German", aliases: ["deu", "de"] },
  { code: "fre", label: "French", aliases: ["fra", "fr"] },
  { code: "spa", label: "Spanish", aliases: ["es"] },
  { code: "ita", label: "Italian", aliases: ["it"] },
  { code: "por", label: "Portuguese", aliases: ["pt"] },
  { code: "dut", label: "Dutch", aliases: ["nld", "nl"] },
  { code: "pol", label: "Polish", aliases: ["pl"] },
  { code: "tur", label: "Turkish", aliases: ["tr"] },
  { code: "rus", label: "Russian", aliases: ["ru"] },
  { code: "ukr", label: "Ukrainian", aliases: ["uk"] },
  { code: "ara", label: "Arabic", aliases: ["ar"] },
  { code: "jpn", label: "Japanese", aliases: ["ja"] },
  { code: "kor", label: "Korean", aliases: ["ko"] },
  { code: "chi", label: "Chinese", aliases: ["zho", "zh"] },
];

/** Compares a preferred code with the language tag of a track (`de`, `deu`, `de-DE`). */
export function matchesLanguage(preferred: string, track: string | null): boolean {
  if (!track) return false;
  const tag = track.toLowerCase().split("-")[0] ?? "";
  if (tag === preferred) return true;
  return LANGUAGES.find((language) => language.code === preferred)?.aliases.includes(tag) ?? false;
}
