import { pictureTexts, type Language, type PictureTexts } from "@maggi-stream/core";
import { useSyncExternalStore } from "react";
import { settingsStore } from "../features/settings/store.ts";
import { de } from "./de.ts";
import { en, type Texts } from "./en.ts";
import { createFormat, type Format } from "./format.ts";

export interface Locale {
  language: Language;
  /** Every text of the interface. */
  t: Texts;
  format: Format;
  /** Names and explanations of the picture settings, shared with the docs. */
  pictureText: PictureTexts;
}

const locale = (language: Language, t: Texts): Locale => ({
  language, t, format: createFormat(language), pictureText: pictureTexts(language),
});

export const LOCALES: Readonly<Record<Language, Locale>> = { en: locale("en", en), de: locale("de", de) };

const systemLanguage = (): Language => (/^de\b/i.test(navigator.language) ? "de" : "en");

function currentLocale(): Locale {
  const { language } = settingsStore.get();
  return LOCALES[language === "system" ? systemLanguage() : language];
}

function subscribe(listener: () => void): () => void {
  const stop = settingsStore.subscribe(listener);
  window.addEventListener("languagechange", listener);
  return () => {
    stop();
    window.removeEventListener("languagechange", listener);
  };
}

/** Texts and formats in the chosen language. Works everywhere, without a provider. */
export const useLocale = (): Locale => useSyncExternalStore(subscribe, currentLocale);

/** Tells browser and screen readers which language the page has. */
export function followLanguage(): () => void {
  const apply = () => {
    document.documentElement.lang = currentLocale().language;
  };
  apply();
  return subscribe(apply);
}
