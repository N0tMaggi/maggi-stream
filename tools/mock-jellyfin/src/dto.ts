import type { Clip } from "./clips.ts";
import { findItem, secondsOf } from "./library.ts";
import type { Item, Version } from "./library.ts";
import type { MediaStore } from "./media-store.ts";
import type { ExternalSubtitle, ExternalSubtitles } from "./remote-subtitles.ts";
import type { UserDataStore } from "./user-data.ts";

export const TICKS = 10_000_000;
/** Changes whenever the artwork changes, like a real image tag. */
export const IMAGE_TAG = "mock1";

const LANGUAGE_NAMES: Readonly<Record<string, string>> = { eng: "English", ger: "German" };

function streams(clip: Clip, external: readonly ExternalSubtitle[]) {
  const language = (code: string): string => LANGUAGE_NAMES[code] ?? code;
  const firstSubtitle = 1 + clip.audio.length;
  return [
    {
      Type: "Video", Index: 0, Codec: clip.video.codec, Profile: clip.video.profile, Level: clip.video.level,
      Width: clip.width, Height: clip.height, BitDepth: clip.video.bitDepth, IsInterlaced: false, IsDefault: true,
      AverageFrameRate: clip.frameRate, RealFrameRate: clip.frameRate, VideoRange: "SDR", VideoRangeType: "SDR",
      DisplayTitle: `${clip.height}p ${clip.video.codec.toUpperCase()} SDR`, IsTextSubtitleStream: false,
    },
    ...clip.audio.map((audio, index) => ({
      Type: "Audio", Index: 1 + index, Codec: audio.codec, Language: audio.language, Title: audio.title,
      Channels: audio.channels, SampleRate: 48_000, IsDefault: index === 0, IsTextSubtitleStream: false,
      DisplayTitle: `${language(audio.language)} - ${audio.codec.toUpperCase()} - ${audio.channels === 6 ? "5.1" : "Stereo"}`,
    })),
    ...clip.subtitles.map((subtitle, index) => ({
      Type: "Subtitle", Index: firstSubtitle + index, Codec: subtitle.codec, Language: subtitle.language, Title: subtitle.title,
      IsDefault: false, IsForced: false, IsExternal: false, IsTextSubtitleStream: subtitle.codec !== "PGSSUB",
      SupportsExternalStream: subtitle.codec !== "PGSSUB",
      DisplayTitle: `${subtitle.title} - ${subtitle.codec.toUpperCase()}`,
    })),
    ...external.map((subtitle, index) => ({
      Type: "Subtitle", Index: firstSubtitle + clip.subtitles.length + index, Codec: "subrip", Language: subtitle.language, Title: subtitle.title,
      IsDefault: false, IsForced: subtitle.isForced, IsHearingImpaired: subtitle.isHearingImpaired, IsExternal: true,
      IsTextSubtitleStream: true, SupportsExternalStream: true, Path: `/media/${clip.file}.${subtitle.file}`,
      DisplayTitle: [
        subtitle.title, language(subtitle.language), subtitle.isHearingImpaired && "Hearing Impaired", subtitle.isForced && "Forced", "SUBRIP", "External",
      ].filter(Boolean).join(" - "),
    })),
  ];
}

export function toMediaSource(media: MediaStore, external: ExternalSubtitles, { id, clip }: Version) {
  const size = media.size(clip);
  return {
    Id: id, Protocol: "File", Type: "Default", Name: clip.name, Container: clip.container, Path: `/media/${clip.file}`,
    Size: size, Bitrate: Math.round((size * 8) / clip.seconds), ETag: IMAGE_TAG, RunTimeTicks: clip.seconds * TICKS,
    IsRemote: false, SupportsDirectPlay: true, SupportsDirectStream: true, SupportsTranscoding: true,
    DefaultAudioStreamIndex: 1, MediaStreams: streams(clip, external.of(id)),
  };
}

function toUserData(item: Item, users: UserDataStore) {
  const data = users.get(item);
  const isParent = item.type === "Series" || item.type === "Season";
  return {
    PlaybackPositionTicks: Math.round(data.positionSeconds * TICKS), PlayCount: data.played ? 1 : 0, IsFavorite: data.favorite,
    Played: users.isPlayed(item), Key: item.id, ItemId: item.id,
    ...(data.positionSeconds > 0 && { PlayedPercentage: (data.positionSeconds / secondsOf(item)) * 100 }),
    ...(isParent && { UnplayedItemCount: users.unplayedCount(item) }),
  };
}

export function toItem(item: Item, users: UserDataStore) {
  const series = findItem(item.seriesId);
  return {
    Id: item.id, ServerId: "mock", Name: item.name, Type: item.type, MediaType: item.versions.length > 0 ? "Video" : "Unknown",
    IsFolder: item.versions.length === 0, Overview: item.overview, Genres: item.genres, ProductionYear: item.year,
    PremiereDate: `${item.year}-05-01T00:00:00.0000000Z`, CommunityRating: item.rating, OfficialRating: item.officialRating,
    ...(item.versions.length > 0 && { RunTimeTicks: secondsOf(item) * TICKS }),
    ImageTags: { Primary: IMAGE_TAG, ...(item.type === "Movie" && { Thumb: IMAGE_TAG }) },
    BackdropImageTags: series ? [] : [IMAGE_TAG],
    ...(series && {
      SeriesId: series.id, SeriesName: series.name, SeriesPrimaryImageTag: IMAGE_TAG,
      ParentBackdropItemId: series.id, ParentBackdropImageTags: [IMAGE_TAG],
    }),
    ...(item.type === "Season" && { IndexNumber: item.seasonNumber }),
    ...(item.type === "Episode" && {
      SeasonId: item.seasonId, SeasonName: `Season ${item.seasonNumber}`, ParentIndexNumber: item.seasonNumber, IndexNumber: item.episodeNumber,
    }),
    UserData: toUserData(item, users),
  };
}

export function toItemDetails(item: Item, users: UserDataStore, media: MediaStore, external: ExternalSubtitles) {
  return {
    ...toItem(item, users),
    Taglines: item.tagline ? [item.tagline] : [],
    Studios: [{ Name: item.studio, Id: IMAGE_TAG }],
    People: item.people.map(({ id, name, role, type }) => ({ Id: id, Name: name, Role: role, Type: type, PrimaryImageTag: IMAGE_TAG })),
    ...(item.versions.length > 0 && { MediaSources: item.versions.map((version) => toMediaSource(media, external, version)) }),
  };
}
