import {
  ApiError, type ItemQuery, type Library, type MediaApi, type MediaItem, type Page, type PlaybackProgress,
  type PlaybackRequest, type SubtitleTrack, type User,
} from "@maggi-stream/core";
import { createFakeItems, fakeDetails, fakeRemoteSubtitles, fakeVersions, GENRES } from "./fakeLibrary.ts";

const LIBRARIES: Library[] = [
  { id: "movies", name: "Movies", kind: "movies" },
  { id: "shows", name: "Shows", kind: "series" },
];
const SESSION_KEY = "maggi-stream.fake-session";

export interface FakeApi extends MediaApi {
  /** Makes every following request fail as if the session had ended. */
  expireSession(): void;
  readonly reports: { kind: "start" | "progress" | "stopped"; progress: PlaybackProgress }[];
}

/** An in-memory server. Any password works except `wrong`. */
export function createFakeApi({ signedIn = false, delayMs = 0, canManageSubtitles = true } = {}): FakeApi {
  const user: User = { id: "user-1", name: "demo", hasAvatar: false, canManageSubtitles };
  const items = createFakeItems();
  const reports: FakeApi["reports"] = [];
  if (signedIn) sessionStorage.setItem(SESSION_KEY, "1");
  let playSession = 0;
  const downloaded = new Map<string, SubtitleTrack[]>();

  const isSignedIn = () => sessionStorage.getItem(SESSION_KEY) === "1";
  const wait = () => new Promise((resolve) => setTimeout(resolve, delayMs));

  async function guarded<T>(answer: () => T): Promise<T> {
    await wait();
    if (!isSignedIn()) throw new ApiError("unauthorized", "No session");
    return answer();
  }
  function find(id: string): MediaItem {
    const item = items.find((candidate) => candidate.id === id);
    if (!item) throw new ApiError("not-found", id);
    return item;
  }
  const page = (result: MediaItem[], offset = 0, limit = 50): Page<MediaItem> => ({
    items: result.slice(offset, offset + limit).map((item) => ({ ...item })), total: result.length,
  });
  const report = (kind: "start" | "progress" | "stopped") => (progress: PlaybackProgress) =>
    guarded(() => void reports.push({ kind, progress }));

  return {
    reports,
    expireSession: () => sessionStorage.removeItem(SESSION_KEY),
    session: async () => {
      await wait();
      return isSignedIn() ? user : null;
    },
    async login(username, password) {
      await wait();
      if (username === "limited") throw new ApiError("rate-limited", "Too many attempts");
      if (username === "offline") throw new ApiError("unreachable", "No answer");
      if (password === "wrong") throw new ApiError("unauthorized", "Wrong password");
      sessionStorage.setItem(SESSION_KEY, "1");
      return user;
    },
    async logout() {
      sessionStorage.removeItem(SESSION_KEY);
    },
    libraries: () => guarded(() => LIBRARIES),
    resume: (limit = 12) => guarded(() => items.filter((item) => item.positionSeconds > 0).slice(0, limit)),
    nextUp: (limit = 12) =>
      guarded(() => items.filter((item) => item.kind === "episode" && item.episodeNumber === 4).slice(0, limit)),
    latest: (libraryId, limit = 16) =>
      guarded(() => items.filter((item) => item.kind === (libraryId === "movies" ? "movie" : "series")).slice(5, 5 + limit)),
    items: (query) => guarded(() => page(filterItems(items, query), query.offset, query.limit)),
    genres: () => guarded(() => GENRES),
    item: (id) => guarded(() => fakeDetails({ ...find(id) })),
    seasons: (seriesId) => guarded(() => items.filter((item) => item.kind === "season" && item.seriesId === seriesId)),
    episodes: (_seriesId, seasonId) => guarded(() => items.filter((item) => item.seasonId === seasonId)),
    similar: (id, limit = 12) => guarded(() => items.filter((item) => item.kind === find(id).kind && item.id !== id).slice(20, 20 + limit)),
    setFavorite: (id, favorite) => guarded(() => void (find(id).favorite = favorite)),
    setPlayed: (id, played) => guarded(() => void Object.assign(find(id), { played, positionSeconds: 0, progress: 0 })),
    searchSubtitles: (_itemId, language) => guarded(() => fakeRemoteSubtitles(language)),
    downloadSubtitle: (itemId, subtitleId) =>
      guarded(() => {
        const language = subtitleId.split("-")[1] ?? "";
        const track = { index: 5, label: `${language} - SUBRIP - External`, language, codec: "subrip", isDefault: false, isForced: false, isText: true, isExternal: true };
        downloaded.set(itemId, [track]);
      }),
    playback: (request) => guarded(() => fakeSource(request, ++playSession, downloaded.get(request.itemId))),
    reportStart: report("start"),
    reportProgress: report("progress"),
    reportStopped: report("stopped"),
    imageUrl: (item, kind) => (item.images[kind] ? fakeImage(item.images[kind].itemId, kind === "poster") : null),
    personImageUrl: (person) => (person.imageTag ? fakeImage(person.id, true) : null),
    avatarUrl: () => null,
  };
}

function filterItems(items: readonly MediaItem[], query: ItemQuery): MediaItem[] {
  const kinds = query.kinds ?? (query.libraryId === "movies" ? ["movie"] : ["movie", "series"]);
  const search = query.search?.toLowerCase();
  const result = items.filter(
    (item) =>
      kinds.includes(item.kind) &&
      (!search || item.title.toLowerCase().includes(search)) &&
      (!query.genre || item.genres.includes(query.genre)) &&
      (!query.favorite || item.favorite) &&
      (!query.unplayed || !item.played),
  );
  const direction = query.descending ? -1 : 1;
  const compare: Partial<Record<NonNullable<ItemQuery["sort"]>, (a: MediaItem, b: MediaItem) => number>> = {
    name: (a, b) => a.title.localeCompare(b.title, "en", { numeric: true }),
    released: (a, b) => (a.year ?? 0) - (b.year ?? 0),
    rating: (a, b) => (a.communityRating ?? 0) - (b.communityRating ?? 0),
  };
  const order = compare[query.sort ?? "name"];
  return order ? result.sort((a, b) => order(a, b) * direction) : result;
}

function fakeSource(request: PlaybackRequest, playSession: number, downloaded: readonly SubtitleTrack[] = []) {
  const versions = fakeVersions(request.itemId);
  const original = versions.find(({ id }) => id === request.versionId) ?? versions[0];
  if (!original) throw new ApiError("not-found", request.itemId);
  const version = { ...original, subtitles: [...original.subtitles, ...downloaded] };
  const transcode = request.maxBitrate !== undefined && request.maxBitrate < (version.bitrate ?? 0);
  return {
    itemId: request.itemId,
    versionId: version.id,
    playSessionId: `play-${playSession}`,
    method: transcode ? ("transcode" as const) : ("direct" as const),
    protocol: transcode ? ("hls" as const) : ("file" as const),
    url: `/fake/${version.id}`,
    startSeconds: request.startSeconds ?? 0,
    durationSeconds: 2700,
    audioIndex: request.audioIndex ?? 1,
    subtitleIndex: request.subtitleIndex ?? null,
    subtitleUrl: null,
    version,
  };
}

const TONES = ["#5b4a3a", "#3c4a52", "#4d5140", "#5a3f42", "#454358", "#3f524c"];

/** Plain shapes in muted tones, so that no foreign image has to be loaded. */
function fakeImage(id: string, portrait: boolean): string {
  const seed = [...id].reduce((sum, character) => (sum * 31 + character.charCodeAt(0)) % 9973, 7);
  const [width, height] = portrait ? [200, 300] : [480, 270];
  const tone = TONES[seed % TONES.length] ?? "#444";
  const light = TONES[(seed + 2) % TONES.length] ?? "#666";
  const horizon = height * (0.55 + (seed % 20) / 100);
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}"><rect width="100%" height="100%" fill="${tone}"/><circle cx="${(seed % 60) + width / 3}" cy="${height * 0.35}" r="${height * 0.13}" fill="#c9bfa8"/><path d="M0 ${horizon}L${width * 0.4} ${horizon - 40}L${width} ${horizon + 20}V${height}H0z" fill="${light}"/><path d="M0 ${horizon + 50}L${width} ${horizon + 25}V${height}H0z" fill="#1f1f1f"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}
