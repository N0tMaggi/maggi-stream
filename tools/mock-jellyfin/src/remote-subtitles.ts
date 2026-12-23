/**
 * A subtitle provider inside of Jellyfin. The language decides what a search
 * finds, so that every case can be tried:
 * English and German have matches, Italian fails, every other language is empty.
 */
import { idOf } from "./ids.ts";

const PROVIDER = "Mock Subtitles";
/** Jellyfin puts the provider in front of the id. */
const PROVIDER_ID = idOf(PROVIDER.toLowerCase());
export const FAILING_LANGUAGE = "ita";

interface Offer {
  key: string;
  release: string;
  downloads: number;
  rating: number;
  hash?: boolean;
  hearingImpaired?: boolean;
  forced?: boolean;
  machine?: boolean;
  /** Seconds until the new track shows up. `null` stands for a download that fails, which Jellyfin does not report. */
  delay: number | null;
}

const OFFERS: readonly Offer[] = [
  { key: "101", release: "Mock.Release.1080p.WEB.x264-DEMO", downloads: 48_210, rating: 8.4, delay: 3 },
  { key: "102", release: "Mock.Release.1080p.BluRay.x265.10bit.With.A.Very.Long.Name.That.Has.To.Wrap-DEMO", downloads: 312, rating: 0, hash: true, delay: 4 },
  { key: "103", release: "Mock.Release.720p.HDTV-DEMO", downloads: 9_120, rating: 6.1, hearingImpaired: true, delay: 3 },
  { key: "104", release: "Mock Release signs only", downloads: 77, rating: 0, forced: true, delay: 3 },
  { key: "105", release: "Mock Release automatic translation", downloads: 60_000, rating: 0, machine: true, delay: 3 },
  { key: "106", release: "Mock Release, provider limit reached", downloads: 5, rating: 0, delay: null },
  { key: "107", release: "Mock Release, slow server", downloads: 4, rating: 0, delay: 40 },
];

export interface ExternalSubtitle {
  /** Name of the file next to the video, without the name of the video. */
  file: string;
  language: string;
  title: string | null;
  isForced: boolean;
  isHearingImpaired: boolean;
}

const idFor = ({ key, hearingImpaired, forced }: Offer, language: string): string =>
  `${PROVIDER_ID}_srt-${language}-${key}${hearingImpaired ? "-sdh" : ""}${forced ? "-forced" : ""}`;

/** `GET /Items/{id}/RemoteSearch/Subtitles/{language}` */
export function searchSubtitles(language: string) {
  if (language !== "eng" && language !== "ger") return [];
  return OFFERS.map((offer) => ({
    ThreeLetterISOLanguageName: language, Id: idFor(offer, language), ProviderName: PROVIDER, Name: offer.release, Format: "srt",
    Author: "demo", Comment: null, DateCreated: "2026-01-01T00:00:00.0000000Z", CommunityRating: offer.rating, FrameRate: 24,
    DownloadCount: offer.downloads, IsHashMatch: offer.hash ?? false, AiTranslated: false, MachineTranslated: offer.machine ?? false,
    Forced: offer.forced ?? false, HearingImpaired: offer.hearingImpaired ?? false,
  }));
}

/** Files next to the videos, by media source id. Lives in memory. */
export class ExternalSubtitles {
  readonly #files = new Map<string, { visibleAt: number; subtitle: ExternalSubtitle }[]>();

  /** `POST /Items/{id}/RemoteSearch/Subtitles/{subtitleId}`. Like Jellyfin, says nothing about failures. */
  download(sourceId: string, subtitleId: string): void {
    const [, language = "", key] = subtitleId.split("-");
    const offer = OFFERS.find((candidate) => candidate.key === key);
    if (!offer || offer.delay === null || idFor(offer, language) !== subtitleId) return;
    const files = this.#files.get(sourceId) ?? [];
    const name = `${language}${offer.forced ? ".forced" : ""}${offer.hearingImpaired ? ".sdh" : ""}`;
    // A second file of the same kind gets a number.
    const count = files.filter(({ subtitle: { file } }) => file.replace(/(\.\d+)?\.srt$/, "") === name).length;
    const title = count > 0 ? String(count - 1) : null;
    const file = `${name}.${title === null ? "" : `${title}.`}srt`;
    files.push({
      visibleAt: Date.now() + offer.delay * 1000,
      subtitle: { file, language, title, isForced: offer.forced ?? false, isHearingImpaired: offer.hearingImpaired ?? false },
    });
    this.#files.set(sourceId, files);
  }

  /** In the order of their names, so a new file can move the others. */
  of(sourceId: string): ExternalSubtitle[] {
    return (this.#files.get(sourceId) ?? []).filter(({ visibleAt }) => visibleAt <= Date.now())
      .map(({ subtitle }) => subtitle).sort((a, b) => (a.file < b.file ? -1 : 1));
  }
}
