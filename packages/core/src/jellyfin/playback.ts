import { ApiError } from "../media.ts";
import type { PlaybackProgress, PlaybackRequest, PlaybackSource } from "../media.ts";
import type { Query, Transport } from "../transport.ts";
import type { DeviceProfile } from "./device-profile.ts";
import type { MediaSourceDto, MediaStreamDto, PlaybackInfoDto } from "./dto.ts";
import { toMediaVersion } from "./map.ts";
import { secondsToTicks, ticksToSeconds } from "./ticks.ts";

/** Jellyfin's index for "no subtitles". */
const NO_SUBTITLES = -1;

const CREDENTIAL_PARAMETERS = new Set(["apikey", "api_key"]);

/** Reasons that leave the video stream as it is and only touch container or audio. */
const REMUX_REASONS = new Set([
  "ContainerNotSupported", "AudioCodecNotSupported", "AudioIsExternal", "SecondaryAudioNotSupported",
  "AudioChannelsNotSupported", "AudioProfileNotSupported", "AudioSampleRateNotSupported",
  "AudioBitDepthNotSupported", "AudioBitrateNotSupported", "UnknownAudioStreamInfo",
  "StreamCountExceedsLimit", "DirectPlayError",
]);

export function playbackInfoBody(request: PlaybackRequest, profile: DeviceProfile): Record<string, unknown> {
  const selectsTrack = request.audioIndex !== undefined || request.subtitleIndex !== undefined;
  return {
    DeviceProfile: profile,
    // The server ignores track indexes without a source id. The default source shares the id of its item.
    MediaSourceId: request.versionId ?? (selectsTrack ? request.itemId.replaceAll("-", "") : undefined),
    AudioStreamIndex: request.audioIndex,
    SubtitleStreamIndex: request.subtitleIndex === null ? NO_SUBTITLES : request.subtitleIndex,
    MaxStreamingBitrate: request.maxBitrate,
    StartTimeTicks: secondsToTicks(request.startSeconds ?? 0),
  };
}

/** Splits a URL built by Jellyfin into path and query, without the access token it carries. */
function parseServerUrl(url: string): { path: string; query: Query } {
  const [path = "", search = ""] = url.split("?", 2);
  const entries = [...new URLSearchParams(search)].filter(([name]) => !CREDENTIAL_PARAMETERS.has(name.toLowerCase()));
  return { path, query: Object.fromEntries(entries) };
}

function conversionMethod(query: Query): "remux" | "transcode" {
  const reasons = String(query["TranscodeReasons"] ?? "").split(",").filter(Boolean);
  return reasons.every((reason) => REMUX_REASONS.has(reason)) ? "remux" : "transcode";
}

function subtitleUrl(
  transport: Transport, itemId: string, source: MediaSourceDto, stream: MediaStreamDto | undefined,
): string | null {
  if (stream?.DeliveryMethod !== "External") return null;
  if (stream.DeliveryUrl && !stream.IsExternalUrl) {
    const { path, query } = parseServerUrl(stream.DeliveryUrl);
    return transport.url(path, query);
  }
  return transport.url(`/Videos/${itemId}/${source.Id}/Subtitles/${stream.Index}/0/Stream.vtt`);
}

export function toPlaybackSource(
  transport: Transport, request: PlaybackRequest, info: PlaybackInfoDto,
): PlaybackSource {
  const source = info.MediaSources?.find((candidate) => candidate.Id === request.versionId) ?? info.MediaSources?.[0];
  if (info.ErrorCode === "NotAllowed") throw new ApiError("forbidden", "You are not allowed to play this title.");
  if (!source?.Id) throw new ApiError("not-found", "There is no playable version of this title.");

  const requestedSubtitle = request.subtitleIndex === undefined ? source.DefaultSubtitleStreamIndex : request.subtitleIndex;
  const subtitle = source.MediaStreams?.find(
    (stream) => stream.Type === "Subtitle" && stream.Index === requestedSubtitle,
  );
  const shared = {
    itemId: request.itemId,
    versionId: source.Id,
    playSessionId: info.PlaySessionId ?? "",
    startSeconds: request.startSeconds ?? 0,
    durationSeconds: source.RunTimeTicks ? ticksToSeconds(source.RunTimeTicks) : null,
    audioIndex: request.audioIndex ?? source.DefaultAudioStreamIndex ?? null,
    subtitleIndex: subtitle?.Index ?? null,
    subtitleUrl: subtitleUrl(transport, request.itemId, source, subtitle),
    version: toMediaVersion(source),
  };

  if (source.SupportsDirectPlay) {
    const url = transport.url(`/Videos/${request.itemId}/stream`, {
      Static: true, MediaSourceId: source.Id, Tag: source.ETag ?? undefined,
    });
    return { ...shared, method: "direct", protocol: "file", url };
  }
  if (source.TranscodingUrl) {
    // The playlist always covers the whole title, so the player seeks to the start position itself.
    const { path, query } = parseServerUrl(source.TranscodingUrl);
    return { ...shared, method: conversionMethod(query), protocol: "hls", url: transport.url(path, query) };
  }
  throw new ApiError("forbidden", "This title needs conversion, which the server does not allow for your account.");
}

const PLAY_METHOD = { direct: "DirectPlay", remux: "DirectStream", transcode: "Transcode" } as const;

export function progressBody({ source, positionSeconds, paused, muted, volume }: PlaybackProgress): Record<string, unknown> {
  return {
    ItemId: source.itemId,
    MediaSourceId: source.versionId,
    PlaySessionId: source.playSessionId,
    PlayMethod: PLAY_METHOD[source.method],
    PositionTicks: secondsToTicks(positionSeconds),
    AudioStreamIndex: source.audioIndex ?? undefined,
    SubtitleStreamIndex: source.subtitleIndex ?? NO_SUBTITLES,
    CanSeek: true,
    IsPaused: paused,
    IsMuted: muted,
    VolumeLevel: Math.round(volume * 100),
  };
}

export function stoppedBody({ source, positionSeconds }: PlaybackProgress): Record<string, unknown> {
  return {
    ItemId: source.itemId,
    MediaSourceId: source.versionId,
    PlaySessionId: source.playSessionId,
    PositionTicks: secondsToTicks(positionSeconds),
  };
}
