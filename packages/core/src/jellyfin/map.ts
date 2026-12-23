import type {
  AudioTrack, ItemKind, Library, MediaItem, MediaItemDetails, MediaVersion, SubtitleTrack, VideoTrack,
} from "../media.ts";
import type { ItemDto, MediaSourceDto, MediaStreamDto } from "./dto.ts";
import { ticksToSeconds } from "./ticks.ts";

const KIND_BY_TYPE: Readonly<Record<string, ItemKind>> = {
  Movie: "movie",
  Series: "series",
  Season: "season",
  Episode: "episode",
  BoxSet: "collection",
  Folder: "folder",
  CollectionFolder: "folder",
  UserView: "folder",
};

const TYPE_BY_KIND: Readonly<Record<ItemKind, string>> = {
  movie: "Movie",
  series: "Series",
  season: "Season",
  episode: "Episode",
  collection: "BoxSet",
  folder: "Folder",
  other: "Video",
};

export const toItemType = (kind: ItemKind): string => TYPE_BY_KIND[kind];

const LIBRARY_KINDS: Readonly<Record<string, Library["kind"]>> = {
  movies: "movies",
  tvshows: "series",
  boxsets: "mixed",
  homevideos: "mixed",
  folders: "mixed",
  unknown: "mixed",
};

/** Returns `null` for libraries without video, such as music or books. */
export function toLibrary(dto: ItemDto): Library | null {
  const kind = dto.CollectionType ? LIBRARY_KINDS[dto.CollectionType] : "mixed";
  return kind ? { id: dto.Id, name: dto.Name ?? "", kind } : null;
}

function image(itemId: string | null | undefined, tag: string | null | undefined) {
  return itemId && tag ? { itemId, tag } : undefined;
}

function toImages(dto: ItemDto): MediaItem["images"] {
  const primary = image(dto.Id, dto.ImageTags?.["Primary"]);
  const seriesPoster = image(dto.SeriesId, dto.SeriesPrimaryImageTag);
  const parentThumb = image(dto.ParentThumbItemId, dto.ParentThumbImageTag);
  const isEpisode = dto.Type === "Episode";

  // The primary image of an episode is a wide still, so it serves as the thumb.
  const poster = isEpisode ? seriesPoster : (primary ?? seriesPoster);
  const thumb = isEpisode ? (primary ?? parentThumb) : (image(dto.Id, dto.ImageTags?.["Thumb"]) ?? parentThumb);
  const backdrop = image(dto.Id, dto.BackdropImageTags?.[0])
    ?? image(dto.ParentBackdropItemId, dto.ParentBackdropImageTags?.[0]);
  const logo = image(dto.Id, dto.ImageTags?.["Logo"]) ?? image(dto.ParentLogoItemId, dto.ParentLogoImageTag);

  return {
    ...(poster && { poster }),
    ...(backdrop && { backdrop }),
    ...(thumb && { thumb }),
    ...(logo && { logo }),
  };
}

export function toMediaItem(dto: ItemDto): MediaItem {
  const kind = KIND_BY_TYPE[dto.Type ?? ""] ?? "other";
  const runtime = dto.RunTimeTicks ? ticksToSeconds(dto.RunTimeTicks) : null;
  const position = ticksToSeconds(dto.UserData?.PlaybackPositionTicks ?? 0);
  const progress = runtime ? position / runtime : (dto.UserData?.PlayedPercentage ?? 0) / 100;
  return {
    id: dto.Id,
    kind,
    title: dto.Name ?? "",
    overview: dto.Overview || null,
    year: dto.ProductionYear ?? null,
    runtimeSeconds: runtime,
    communityRating: dto.CommunityRating ?? null,
    officialRating: dto.OfficialRating || null,
    genres: dto.Genres ?? [],
    seriesId: dto.SeriesId ?? null,
    seriesTitle: dto.SeriesName ?? null,
    seasonId: kind === "season" ? dto.Id : (dto.SeasonId ?? null),
    seasonNumber: (kind === "season" ? dto.IndexNumber : dto.ParentIndexNumber) ?? null,
    episodeNumber: kind === "episode" ? (dto.IndexNumber ?? null) : null,
    images: toImages(dto),
    played: dto.UserData?.Played ?? false,
    favorite: dto.UserData?.IsFavorite ?? false,
    positionSeconds: position,
    progress: Math.min(1, Math.max(0, progress)),
    unplayedCount: dto.UserData?.UnplayedItemCount ?? 0,
  };
}

export function toMediaItemDetails(dto: ItemDto): MediaItemDetails {
  return {
    ...toMediaItem(dto),
    tagline: dto.Taglines?.[0] || null,
    studios: (dto.Studios ?? []).flatMap((studio) => studio.Name || []),
    people: (dto.People ?? []).flatMap((person) =>
      person.Id && person.Name
        ? { id: person.Id, name: person.Name, role: person.Role || null, imageTag: person.PrimaryImageTag ?? null }
        : [],
    ),
    versions: (dto.MediaSources ?? []).map(toMediaVersion),
  };
}

const label = (stream: MediaStreamDto): string =>
  stream.DisplayTitle || stream.Title || stream.Language || `Track ${stream.Index}`;

function toVideoTrack(stream: MediaStreamDto): VideoTrack {
  return {
    codec: stream.Codec ?? "unknown",
    width: stream.Width ?? 0,
    height: stream.Height ?? 0,
    bitrate: stream.BitRate ?? null,
    frameRate: stream.RealFrameRate ?? stream.AverageFrameRate ?? null,
    range: stream.VideoRange === "HDR" ? "HDR" : "SDR",
  };
}

function toAudioTrack(stream: MediaStreamDto): AudioTrack {
  return {
    index: stream.Index,
    label: label(stream),
    language: stream.Language ?? null,
    codec: stream.Codec ?? "unknown",
    channels: stream.Channels ?? null,
    isDefault: stream.IsDefault ?? false,
    isExternal: stream.IsExternal ?? false,
  };
}

function toSubtitleTrack(stream: MediaStreamDto): SubtitleTrack {
  return {
    index: stream.Index,
    label: label(stream),
    language: stream.Language ?? null,
    codec: stream.Codec ?? "unknown",
    isDefault: stream.IsDefault ?? false,
    isExternal: stream.IsExternal ?? false,
    isForced: stream.IsForced ?? false,
    isText: stream.IsTextSubtitleStream ?? false,
  };
}

export function toMediaVersion(source: MediaSourceDto): MediaVersion {
  const streams = source.MediaStreams ?? [];
  const video = streams.find((stream) => stream.Type === "Video");
  return {
    id: source.Id ?? "",
    name: source.Name ?? "",
    container: source.Container ?? null,
    sizeBytes: source.Size ?? null,
    bitrate: source.Bitrate ?? null,
    video: video ? toVideoTrack(video) : null,
    audio: streams.filter((stream) => stream.Type === "Audio").map(toAudioTrack),
    subtitles: streams.filter((stream) => stream.Type === "Subtitle").map(toSubtitleTrack),
  };
}
