import { LANGUAGES, matchesLanguage } from "../settings/languages.ts";
import { settingsStore, useSettings } from "../settings/store.ts";

const FALLBACK = "eng";

/** The last search counts first, then the preferred subtitles, then the browser. */
export function searchLanguage(last: string | null, preferred: string | null, browser: readonly string[]): string {
  const isOffered = (code: string | null) => LANGUAGES.some((language) => language.code === code);
  if (last && isOffered(last)) return last;
  if (preferred && isOffered(preferred)) return preferred;
  for (const tag of browser) {
    const match = LANGUAGES.find(({ code }) => matchesLanguage(code, tag));
    if (match) return match.code;
  }
  return FALLBACK;
}

export function useSearchLanguage(): [language: string, change: (language: string) => void] {
  const last = useSettings((settings) => settings.subtitleSearchLanguage);
  const preferred = useSettings((settings) => settings.playback.subtitleLanguage);
  return [
    searchLanguage(last, preferred, navigator.languages),
    (language) => settingsStore.update(() => ({ subtitleSearchLanguage: language })),
  ];
}
