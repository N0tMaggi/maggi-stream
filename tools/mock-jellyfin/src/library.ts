import { CLIPS } from "./clips.ts";
import type { Clip } from "./clips.ts";
import { idOf } from "./ids.ts";

export interface Version {
  id: string;
  clip: Clip;
}

export interface Item {
  id: string;
  type: "Movie" | "Series" | "Season" | "Episode";
  libraryId: string;
  name: string;
  overview: string;
  tagline?: string;
  year: number;
  genres: string[];
  rating: number;
  officialRating: string;
  addedAt: number;
  studio: string;
  people: { id: string; name: string; role: string; type: "Actor" | "Director" }[];
  seriesId?: string;
  seasonId?: string;
  seasonNumber?: number;
  episodeNumber?: number;
  versions: Version[];
}

export const MOVIES = idOf("library:movies");
export const SHOWS = idOf("library:shows");
export const LIBRARIES = [
  { id: MOVIES, name: "Movies", collectionType: "movies" },
  { id: SHOWS, name: "Shows", collectionType: "tvshows" },
];

const CAST = [
  "Ilva Marsk", "Tomas Reyk", "Nadja Orlin", "Bram Ostevik", "Celia Vant", "Jorin Hale", "Mirea Tosk", "Anselm Quay",
];

function people(seed: number, roles: string[]): Item["people"] {
  const pick = (offset: number): string => CAST[(seed * 3 + offset) % CAST.length] ?? "";
  return [
    ...roles.map((role, index) => ({ id: idOf(`person:${pick(index)}`), name: pick(index), role, type: "Actor" as const })),
    { id: idOf(`person:${pick(5)}`), name: pick(5), role: "", type: "Director" as const },
  ];
}

interface FilmSeed {
  name: string;
  year: number;
  genres: string[];
  rating: number;
  officialRating: string;
  tagline: string;
  overview: string;
  roles: string[];
  clips: Clip[];
}

const { lowBitrate, fullHd, chart, classic, hevc } = CLIPS;

const FILMS: FilmSeed[] = [
  { name: "Night Freight", year: 2021, genres: ["Thriller", "Crime"], rating: 7.8, officialRating: "FSK-16", tagline: "Eleven wagons. One is not on the list.", roles: ["Vera Lind", "Dispatcher"], clips: [lowBitrate, fullHd],
    overview: "A dispatcher notices an extra wagon on the last train of the night and follows it across three borders before anyone else can count again." },
  { name: "The Copper Tide", year: 2018, genres: ["Drama", "Adventure"], rating: 7.1, officialRating: "FSK-12", tagline: "The sea gives back what it is owed.", roles: ["Harbour master", "Diver"], clips: [fullHd],
    overview: "When the water in a mining bay turns red, a diver and the harbour master search for the wreck that everybody in town denies." },
  { name: "Low Sun", year: 2023, genres: ["Science Fiction", "Drama"], rating: 8.2, officialRating: "FSK-12", tagline: "Forty minutes of daylight left.", roles: ["Captain Ode", "Navigator"], clips: [hevc],
    overview: "On a slowly rotating world, the crew of a harvester has to stay ahead of the night. Then the engine stops." },
  { name: "Harbour Nine", year: 2015, genres: ["Crime"], rating: 6.7, officialRating: "FSK-16", tagline: "Nobody loads here after dark.", roles: ["Inspector Roth", "Crane operator"], clips: [chart],
    overview: "An inspector close to retirement gets one last file: a dock that has not officially existed for twenty years." },
  { name: "Static Bloom", year: 2020, genres: ["Science Fiction", "Mystery"], rating: 7.4, officialRating: "FSK-12", tagline: "Listen between the stations.", roles: ["Radio host", "Engineer"], clips: [lowBitrate],
    overview: "A late night radio host hears her own show, broadcast one day ahead, hidden in the noise between two frequencies." },
  { name: "A Field of Engines", year: 2012, genres: ["Drama"], rating: 6.9, officialRating: "FSK-6", tagline: "Some things are worth repairing.", roles: ["Grandfather", "Milo"], clips: [chart],
    overview: "A boy spends a summer among the abandoned tractors of his grandfather and gets every single one to run again." },
  { name: "The Quiet Meridian", year: 2022, genres: ["Adventure", "Mystery"], rating: 7.6, officialRating: "FSK-12", tagline: "Every map leaves something out.", roles: ["Cartographer", "Guide"], clips: [fullHd],
    overview: "A cartographer discovers that a line on all old maps is not an error, but a warning." },
  { name: "Paper Satellites", year: 2019, genres: ["Animation", "Family"], rating: 7.9, officialRating: "FSK-0", tagline: "Fold. Launch. Repeat.", roles: ["Pia (voice)", "Control (voice)"], clips: [chart],
    overview: "Two siblings send folded satellites from their roof. One evening, one of them answers." },
  { name: "Glass Orchard", year: 2016, genres: ["Mystery", "Drama"], rating: 6.4, officialRating: "FSK-16", tagline: "Do not pick anything that rings.", roles: ["The gardener", "The buyer"], clips: [lowBitrate],
    overview: "A gardener inherits an orchard whose fruit is made of glass, and with it the visitors who come at night to count." },
  { name: "Last Tram to Veldt", year: 2024, genres: ["Comedy", "Adventure"], rating: 7.0, officialRating: "FSK-6", tagline: "Next stop: unknown.", roles: ["The driver", "Seven passengers"], clips: [fullHd],
    overview: "Seven passengers and a driver miss the terminus by one stop and end up in a town that is on no timetable." },
  { name: "Umber", year: 2009, genres: ["Thriller"], rating: 6.2, officialRating: "FSK-16", tagline: "The picture is still wet.", roles: ["Restorer", "Collector"], clips: [classic],
    overview: "A restorer uncovers a face underneath a famous painting. It belongs to somebody she met yesterday." },
  { name: "Cold Signal", year: 2025, genres: ["Science Fiction", "Thriller"], rating: 8.0, officialRating: "FSK-16", tagline: "It was never lost.", roles: ["Station lead", "Technician"], clips: [hevc, lowBitrate],
    overview: "The crew of an Arctic station receives the emergency call of an expedition that sets out next week." },
];

const SERIES = [
  { name: "Lantern Street", year: 2022, genres: ["Crime", "Mystery"], rating: 8.4, officialRating: "FSK-12",
    overview: "Every episode follows one house in the same street through the same night.",
    seasons: [["Number 1", "Number 4", "Number 7", "The Corner Shop", "Number 12"], ["Number 13", "The Empty Lot", "Number 21", "All Lights On"]] },
  { name: "The Relay", year: 2020, genres: ["Science Fiction"], rating: 7.7, officialRating: "FSK-12",
    overview: "Four generations look after the same transmitter on a moon that nobody is allowed to leave.",
    seasons: [["Handover", "Dead Air", "Night Shift", "Echo", "Long Wave", "Sign-off"]] },
  { name: "Salt and Circuit", year: 2024, genres: ["Drama", "Comedy"], rating: 7.2, officialRating: "FSK-6",
    overview: "A failed chef and a retired electrician run a repair café in a former salt works.",
    seasons: [["Opening Day", "Short Circuit", "Table Four"], ["Reopening", "Overload", "The Critic"]] },
];

const DAY_MS = 86_400_000;
const NEWEST = Date.UTC(2026, 11, 1);

const versions = (itemId: string, clips: Clip[]): Version[] =>
  // As in Jellyfin, the default version shares the id of its item.
  clips.map((clip, index) => ({ id: index === 0 ? itemId : idOf(`${itemId}:${clip.file}`), clip }));

function film({ clips, roles, ...seed }: FilmSeed, index: number): Item {
  const id = idOf(`movie:${seed.name}`);
  return {
    ...seed, id, type: "Movie", libraryId: MOVIES, studio: "Kestrel Yard Pictures",
    addedAt: NEWEST - index * 5 * DAY_MS, people: people(index, roles), versions: versions(id, clips),
  };
}

function series({ seasons, ...seed }: (typeof SERIES)[number], index: number): Item[] {
  const id = idOf(`series:${seed.name}`);
  const base = {
    ...seed, libraryId: SHOWS, studio: "Meridian Television", people: people(index + 20, ["Lead", "Neighbour", "Stranger"]),
    addedAt: NEWEST - index * 9 * DAY_MS, versions: [],
  };
  const children = seasons.flatMap((titles, seasonIndex): Item[] => {
    const seasonNumber = seasonIndex + 1;
    const seasonId = idOf(`${id}:s${seasonNumber}`);
    const season: Item = {
      ...base, id: seasonId, type: "Season", name: `Season ${seasonNumber}`, year: seed.year + seasonIndex, seriesId: id, seasonNumber,
    };
    const episodes = titles.map((name, episodeIndex): Item => {
      const episodeId = idOf(`${seasonId}:e${episodeIndex + 1}`);
      return {
        ...base, id: episodeId, type: "Episode", name, year: seed.year + seasonIndex, seriesId: id, seasonId, seasonNumber,
        episodeNumber: episodeIndex + 1, overview: `${name}: the story of ${seed.name} goes on, and not everybody likes where it is heading.`,
        versions: versions(episodeId, [episodeIndex % 2 === 0 ? lowBitrate : chart]),
      };
    });
    return [season, ...episodes];
  });
  return [{ ...base, id, type: "Series" }, ...children];
}

export const ITEMS: readonly Item[] = [...FILMS.map(film), ...SERIES.flatMap(series)];
const BY_ID = new Map(ITEMS.map((item) => [item.id, item]));

/** Accepts ids with and without dashes. */
export const findItem = (id: string | undefined): Item | undefined => BY_ID.get(id?.replaceAll("-", "").toLowerCase() ?? "");
export const childrenOf = (id: string, type: Item["type"]): Item[] =>
  ITEMS.filter((item) => item.type === type && (item.seriesId === id || item.seasonId === id));
export const secondsOf = (item: Item): number => item.versions[0]?.clip.seconds ?? 0;
