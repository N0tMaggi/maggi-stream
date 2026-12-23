/** Normalised view of a Jellyfin library. The UI never sees raw Jellyfin DTOs. */

export type ItemKind = "movie" | "series" | "season" | "episode" | "collection" | "folder" | "other";
export type ImageKind = "poster" | "backdrop" | "thumb" | "logo";

export interface User {
  id: string;
  name: string;
  hasAvatar: boolean;
  /** May search and download subtitles for titles on the server. */
  canManageSubtitles: boolean;
}

export interface Library {
  id: string;
  name: string;
  kind: "movies" | "series" | "mixed";
}

export interface MediaItem {
  id: string;
  kind: ItemKind;
  title: string;
  overview: string | null;
  year: number | null;
  runtimeSeconds: number | null;
  communityRating: number | null;
  officialRating: string | null;
  genres: string[];
  seriesId: string | null;
  seriesTitle: string | null;
  seasonId: string | null;
  seasonNumber: number | null;
  episodeNumber: number | null;
  /** Image tags by kind. A missing kind means the server has no such image. */
  images: Partial<Record<ImageKind, { itemId: string; tag: string }>>;
  played: boolean;
  favorite: boolean;
  positionSeconds: number;
  /** 0 to 1. */
  progress: number;
  unplayedCount: number;
}

export interface Person {
  id: string;
  name: string;
  role: string | null;
  imageTag: string | null;
}

export interface MediaItemDetails extends MediaItem {
  tagline: string | null;
  studios: string[];
  people: Person[];
  versions: MediaVersion[];
}

export interface MediaVersion {
  id: string;
  name: string;
  container: string | null;
  sizeBytes: number | null;
  bitrate: number | null;
  video: VideoTrack | null;
  audio: AudioTrack[];
  subtitles: SubtitleTrack[];
}

export interface VideoTrack {
  codec: string;
  width: number;
  height: number;
  bitrate: number | null;
  frameRate: number | null;
  range: "SDR" | "HDR";
}

export interface AudioTrack {
  /** Jellyfin stream index. */
  index: number;
  /** Empty when neither the server nor the file has a name for the track. */
  label: string;
  language: string | null;
  codec: string;
  channels: number | null;
  isDefault: boolean;
  /** True for a separate file next to the video, which the video itself does not contain. */
  isExternal: boolean;
}

export interface SubtitleTrack {
  index: number;
  /** Empty when neither the server nor the file has a name for the track. */
  label: string;
  language: string | null;
  codec: string;
  isDefault: boolean;
  isForced: boolean;
  /** True for a separate file next to the video, which the video itself does not contain. */
  isExternal: boolean;
  /** Text tracks render in the client, image tracks need the server to burn them in. */
  isText: boolean;
}

/** A subtitle file that a provider installed in Jellyfin offers for download. */
export interface RemoteSubtitle {
  id: string;
  /** Name of the release it was made for, or of the provider if it has none. */
  name: string;
  provider: string;
  format: string | null;
  downloads: number | null;
  rating: number | null;
  /** Made for exactly this file, so the timing fits. */
  isHashMatch: boolean;
  isHearingImpaired: boolean;
  /** Only covers signs and passages in a foreign language. */
  isForced: boolean;
  isMachineTranslated: boolean;
}

export interface ItemQuery {
  libraryId?: string;
  kinds?: ItemKind[];
  search?: string;
  genre?: string;
  favorite?: boolean;
  unplayed?: boolean;
  sort?: "name" | "added" | "released" | "rating" | "random";
  descending?: boolean;
  offset?: number;
  limit?: number;
}

export interface Page<T> {
  items: T[];
  total: number;
}

export interface PlaybackRequest {
  itemId: string;
  versionId?: string;
  audioIndex?: number;
  /** `null` switches subtitles off, `undefined` keeps the server's choice. */
  subtitleIndex?: number | null;
  startSeconds?: number;
  /** Bits per second. `undefined` means original quality. */
  maxBitrate?: number;
}

export interface PlaybackSource {
  itemId: string;
  versionId: string;
  playSessionId: string;
  method: "direct" | "remux" | "transcode";
  protocol: "file" | "hls";
  /** Never contains credentials. The desktop shell authenticates mpv itself. */
  url: string;
  startSeconds: number;
  durationSeconds: number | null;
  audioIndex: number | null;
  subtitleIndex: number | null;
  /** File for the selected text track, if it is not part of the stream. WebVTT on the web, the original format for mpv. */
  subtitleUrl: string | null;
  version: MediaVersion;
}

export interface PlaybackProgress {
  source: PlaybackSource;
  positionSeconds: number;
  paused: boolean;
  muted: boolean;
  /** 0 to 1. */
  volume: number;
}

/** Thrown by every `MediaApi` method. */
export class ApiError extends Error {
  readonly code: "unauthorized" | "forbidden" | "not-found" | "rate-limited" | "unreachable" | "unknown";
  constructor(code: ApiError["code"], message: string) {
    super(message);
    this.name = "ApiError";
    this.code = code;
  }
}

export interface MediaApi {
  /** Resolves to `null` when nobody is signed in. */
  session(): Promise<User | null>;
  login(username: string, password: string): Promise<User>;
  logout(): Promise<void>;

  libraries(): Promise<Library[]>;
  resume(limit?: number): Promise<MediaItem[]>;
  nextUp(limit?: number): Promise<MediaItem[]>;
  latest(libraryId: string, limit?: number): Promise<MediaItem[]>;
  items(query: ItemQuery): Promise<Page<MediaItem>>;
  genres(libraryId: string): Promise<string[]>;
  item(id: string): Promise<MediaItemDetails>;
  seasons(seriesId: string): Promise<MediaItem[]>;
  episodes(seriesId: string, seasonId: string): Promise<MediaItem[]>;
  similar(id: string, limit?: number): Promise<MediaItem[]>;

  setFavorite(id: string, favorite: boolean): Promise<void>;
  setPlayed(id: string, played: boolean): Promise<void>;

  /** `language` has three letters (ISO 639-2). Best match first. */
  searchSubtitles(itemId: string, language: string): Promise<RemoteSubtitle[]>;
  /**
   * Stores the subtitle on the server. Jellyfin reports success even if the
   * provider refused. Only a new track in `playback` proves that it worked.
   */
  downloadSubtitle(itemId: string, subtitleId: string): Promise<void>;

  playback(request: PlaybackRequest): Promise<PlaybackSource>;
  reportStart(progress: PlaybackProgress): Promise<void>;
  reportProgress(progress: PlaybackProgress): Promise<void>;
  /** Must survive the page being closed (`fetch` with `keepalive`). */
  reportStopped(progress: PlaybackProgress): Promise<void>;

  imageUrl(item: MediaItem, kind: ImageKind, width: number): string | null;
  personImageUrl(person: Person, width: number): string | null;
  avatarUrl(user: User): string | null;
}
