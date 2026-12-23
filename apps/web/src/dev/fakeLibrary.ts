import type { ItemKind, MediaItem, MediaItemDetails, MediaVersion, RemoteSubtitle } from "@maggi-stream/core";

/** Invented titles for development and tests. */

const FIRST = ["Silent", "Northern", "Paper", "Golden", "Hollow", "Distant", "Broken", "Electric", "Winter", "Glass"];
const SECOND = ["Harbor", "Signal", "Orchard", "Machine", "Letters", "Tide", "Archive", "Circus", "Meridian", "Garden"];
export const GENRES = ["Animation", "Comedy", "Documentary", "Drama", "Science fiction", "Thriller"];
const MOVIE_COUNT = 2400;
const SERIES_COUNT = 24;

const image = (itemId: string) => ({ itemId, tag: "1" });

function item(id: string, kind: ItemKind, title: string, seed: number, extra: Partial<MediaItem> = {}): MediaItem {
  return {
    id, kind, title,
    overview:
      "A harbor town loses its only radio station overnight. The former sound engineer starts looking for the last broadcast and finds recordings nobody remembers making.",
    year: 1980 + ((seed * 7) % 46),
    runtimeSeconds: 5400 + ((seed * 137) % 3600),
    communityRating: 5 + ((seed * 13) % 45) / 10,
    officialRating: seed % 3 ? "PG-13" : "R",
    genres: [GENRES[seed % GENRES.length] ?? "Drama", GENRES[(seed * 5 + 1) % GENRES.length] ?? "Comedy"],
    seriesId: null, seriesTitle: null, seasonId: null, seasonNumber: null, episodeNumber: null,
    images: { poster: image(id), backdrop: image(id), thumb: image(id) },
    played: seed % 4 === 0, favorite: seed % 9 === 0,
    positionSeconds: 0, progress: 0, unplayedCount: 0,
    ...extra,
  };
}

const titleFor = (seed: number) => {
  const name = `${FIRST[seed % 10]} ${SECOND[Math.floor(seed / 10) % 10]}`;
  return seed < 100 ? name : `${name} ${Math.floor(seed / 100) + 1}`;
};

export function createFakeItems(): MediaItem[] {
  const movies = Array.from({ length: MOVIE_COUNT }, (_, seed) =>
    item(`movie-${seed}`, "movie", titleFor(seed), seed,
      seed % 40 === 2 ? { positionSeconds: 2100, progress: 0.34, played: false } : {}),
  );
  const series = Array.from({ length: SERIES_COUNT }, (_, seed) =>
    item(`series-${seed}`, "series", `The ${titleFor(seed * 11 + 3)}`, seed + 3, { unplayedCount: seed % 5, runtimeSeconds: 2700 }),
  );
  const seasons = series.flatMap((show) =>
    [1, 2].map((number) =>
      item(`${show.id}-s${number}`, "season", `Season ${number}`, number, {
        seriesId: show.id, seriesTitle: show.title, seasonNumber: number, images: { poster: image(show.id) },
      }),
    ),
  );
  const episodes = seasons.flatMap((season, seed) =>
    Array.from({ length: 8 }, (_, index) =>
      item(`${season.id}-e${index + 1}`, "episode", `${SECOND[(index + seed) % 10]}`, seed + index, {
        seriesId: season.seriesId, seriesTitle: season.seriesTitle, seasonId: season.id,
        seasonNumber: season.seasonNumber, episodeNumber: index + 1, runtimeSeconds: 2700,
        played: index < 2, favorite: false,
        ...(index === 2 && seed % 6 === 0 ? { positionSeconds: 900, progress: 0.33 } : {}),
      }),
    ),
  );
  return [...movies, ...series, ...seasons, ...episodes];
}

/** Has no subtitles of its own. */
export const WITHOUT_SUBTITLES = "movie-3";

export function fakeRemoteSubtitles(language: string): RemoteSubtitle[] {
  if (language !== "eng" && language !== "ger") return [];
  const base = {
    provider: "Fake provider", format: "srt", rating: null, isHashMatch: false, isHearingImpaired: false, isForced: false, isMachineTranslated: false,
  };
  return [
    { ...base, id: `srt-${language}-1`, name: "Silent.Harbor.1080p.WEB", downloads: 120, isHashMatch: true },
    { ...base, id: `srt-${language}-2`, name: "Silent.Harbor.720p.HDTV", downloads: 5400, rating: 8.5, isHearingImpaired: true },
    { ...base, id: `srt-${language}-3`, name: "Silent Harbor", downloads: 1, isMachineTranslated: true, isForced: true },
  ];
}

export function fakeVersions(id: string): MediaVersion[] {
  const audio = [
    { index: 1, label: "English 5.1", language: "eng", codec: "ac3", channels: 6, isDefault: true, isExternal: false },
    { index: 2, label: "German stereo", language: "ger", codec: "aac", channels: 2, isDefault: false, isExternal: false },
  ];
  const subtitles = id === WITHOUT_SUBTITLES ? [] : [
    { index: 3, label: "English", language: "eng", codec: "subrip", isDefault: false, isForced: false, isText: true, isExternal: false },
    { index: 4, label: "German", language: "ger", codec: "pgssub", isDefault: false, isForced: false, isText: false, isExternal: false },
  ];
  return [
    {
      id: `${id}-1080`, name: "1080p", container: "mp4", sizeBytes: 3_400_000_000, bitrate: 4_600_000,
      video: { codec: "h264", width: 1920, height: 1080, bitrate: 4_200_000, frameRate: 23.976, range: "SDR" },
      audio, subtitles,
    },
    {
      id: `${id}-2160`, name: "4K HDR", container: "mkv", sizeBytes: 41_000_000_000, bitrate: 52_000_000,
      video: { codec: "hevc", width: 3840, height: 2160, bitrate: 50_000_000, frameRate: 23.976, range: "HDR" },
      audio, subtitles,
    },
  ];
}

export function fakeDetails(base: MediaItem): MediaItemDetails {
  const playable = base.kind === "movie" || base.kind === "episode";
  return {
    ...base,
    tagline: base.kind === "movie" ? "The last broadcast never ended." : null,
    studios: ["Lighthouse Pictures"],
    people: ["Ada Brandt", "Jonas Weil", "Mira Okafor", "Tom Ellery", "Sana Lindqvist", "Leo Marchetti"].map(
      (name, index) => ({ id: `person-${index}`, name, role: index === 0 ? "Director" : `Character ${index}`, imageTag: index % 2 ? "1" : null }),
    ),
    versions: playable ? fakeVersions(base.id) : [],
  };
}
