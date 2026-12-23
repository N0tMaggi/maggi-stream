import type { ApiError } from "@maggi-stream/core";

/** Everything a user reads about finding subtitles, in one language. */
export interface SubtitleText {
  find: string;
  description: string;
  language: string;
  searching: string;
  results: string;
  emptyTitle: string;
  empty: string;
  searchAgain: string;
  exactMatch: string;
  exactMatchHelp: string;
  downloads(count: number): string;
  rating(value: number): string;
  hearingImpaired: string;
  forced: string;
  machineTranslated: string;
  downloading: string;
  waiting: string;
  late: string;
  keepWaiting: string;
  /** For the short message while the dialog is closed. */
  notAdded: string;
  added: string;
  problems: Readonly<Record<"forbidden" | "rate-limited" | "unreachable" | "not-found" | "unknown", string>>;
}

export const SUBTITLE_TEXT: Readonly<Record<"en" | "de", SubtitleText>> = {
  en: {
    find: "Find subtitles",
    description: "Jellyfin downloads the file and keeps it for everyone who watches this title.",
    language: "Language",
    searching: "Searching",
    results: "Matches",
    emptyTitle: "Nothing found",
    empty: "Try another language. Jellyfin gives the same answer when no subtitle provider is installed, or when the provider has an error or has reached its limit.",
    searchAgain: "Search again",
    exactMatch: "Made for this file",
    exactMatchHelp: "The timing fits your file",
    downloads: (count) => `${count.toLocaleString("en")} ${count === 1 ? "download" : "downloads"}`,
    rating: (value) => `Rated ${value.toLocaleString("en", { maximumFractionDigits: 1 })}`,
    hearingImpaired: "For the hard of hearing",
    forced: "Foreign passages only",
    machineTranslated: "Machine translated",
    downloading: "Jellyfin is downloading the file",
    waiting: "Waiting until Jellyfin has added the subtitles",
    late: "The subtitles have not shown up yet. Jellyfin may still be busy, or the download failed, for example because the daily limit of the provider is reached. Jellyfin does not say which. The Jellyfin log has the details.",
    keepWaiting: "Keep waiting",
    notAdded: "The subtitles were not added. Open Find subtitles for details.",
    added: "Subtitles added",
    problems: {
      forbidden: "Your account may not download subtitles. An administrator can change this in Jellyfin: open your user and turn on \"Allow this user to edit subtitles\".",
      "rate-limited": "Too many searches in a short time. Wait a few minutes and try again.",
      unreachable: "Jellyfin or the subtitle provider takes too long to answer. Try again later.",
      "not-found": "Jellyfin does not have this title or this subtitle file any more.",
      unknown: "Jellyfin or the subtitle provider reported an error. Try again later.",
    },
  },
  de: {
    find: "Untertitel suchen",
    description: "Jellyfin lädt die Datei herunter und behält sie für alle, die diesen Titel ansehen.",
    language: "Sprache",
    searching: "Suche läuft",
    results: "Treffer",
    emptyTitle: "Nichts gefunden",
    empty: "Versuche eine andere Sprache. Jellyfin antwortet genauso, wenn kein Untertitel-Anbieter installiert ist, der Anbieter einen Fehler meldet oder sein Limit erreicht ist.",
    searchAgain: "Erneut suchen",
    exactMatch: "Passt genau zu dieser Datei",
    exactMatchHelp: "Die Zeiten passen zu deiner Datei",
    downloads: (count) => `${count.toLocaleString("de")} ${count === 1 ? "Download" : "Downloads"}`,
    rating: (value) => `Bewertung ${value.toLocaleString("de", { maximumFractionDigits: 1 })}`,
    hearingImpaired: "Für Hörgeschädigte",
    forced: "Nur fremdsprachige Stellen",
    machineTranslated: "Maschinell übersetzt",
    downloading: "Jellyfin lädt die Datei herunter",
    waiting: "Warten, bis Jellyfin die Untertitel hinzugefügt hat",
    late: "Die Untertitel sind noch nicht da. Vielleicht ist Jellyfin noch beschäftigt, oder der Download ist fehlgeschlagen, zum Beispiel weil das Tageslimit des Anbieters erreicht ist. Jellyfin verrät nicht, was zutrifft. Genaueres steht im Protokoll von Jellyfin.",
    keepWaiting: "Weiter warten",
    notAdded: "Die Untertitel wurden nicht hinzugefügt. Mehr dazu unter „Untertitel suchen“.",
    added: "Untertitel hinzugefügt",
    problems: {
      forbidden: "Dein Konto darf keine Untertitel herunterladen. Ein Administrator kann das in Jellyfin ändern: deinen Benutzer öffnen und „Erlaube diesem Nutzer, Untertitel zu bearbeiten“ einschalten.",
      "rate-limited": "Zu viele Suchen in kurzer Zeit. Warte ein paar Minuten und versuche es noch einmal.",
      unreachable: "Jellyfin oder der Untertitel-Anbieter braucht zu lange für eine Antwort. Versuche es später noch einmal.",
      "not-found": "Jellyfin hat diesen Titel oder diese Untertiteldatei nicht mehr.",
      unknown: "Jellyfin oder der Untertitel-Anbieter hat einen Fehler gemeldet. Versuche es später noch einmal.",
    },
  },
};

/** The language in use. The only place to change once the app has a catalogue. */
export const text = SUBTITLE_TEXT.en;

export function problemText(error: unknown): string {
  const code = (error as Partial<ApiError> | null)?.code;
  return (code && code !== "unauthorized" && text.problems[code]) || text.problems.unknown;
}
