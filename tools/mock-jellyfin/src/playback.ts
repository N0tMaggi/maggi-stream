/** A small version of Jellyfin's StreamBuilder: direct play, remux or transcode. */
import { randomUUID } from "node:crypto";
import { toMediaSource } from "./dto.ts";
import type { Item } from "./library.ts";
import type { MediaStore } from "./media-store.ts";
import type { ExternalSubtitles } from "./remote-subtitles.ts";

interface CodecRule {
  Container?: string;
  VideoCodec?: string;
  AudioCodec?: string;
}

export interface PlaybackInfoRequest {
  MediaSourceId?: string;
  AudioStreamIndex?: number;
  SubtitleStreamIndex?: number;
  MaxStreamingBitrate?: number;
  DeviceProfile?: {
    MaxStreamingBitrate?: number;
    DirectPlayProfiles?: CodecRule[];
    TranscodingProfiles?: CodecRule[];
    CodecProfiles?: { Conditions?: { Property?: string }[] }[];
    SubtitleProfiles?: { Format?: string; Method?: string }[];
  };
}

/** Jellyfin's default when neither the request nor the profile has a limit. */
const DEFAULT_MAX_BITRATE = 8_000_000;

/** An empty list accepts everything, as in Jellyfin. */
const accepts = (list: string | undefined, value: string): boolean =>
  !list || value.split(",").some((entry) => list.toLowerCase().split(",").includes(entry.toLowerCase()));

export function playbackInfo(
  item: Item, request: PlaybackInfoRequest, media: MediaStore, external: ExternalSubtitles, token: string, deviceId: string,
) {
  const versions = item.versions.filter(({ id }) => !request.MediaSourceId || id === request.MediaSourceId);
  if (versions.length === 0) return { MediaSources: [], ErrorCode: "NoCompatibleStream" };
  const playSessionId = randomUUID().replaceAll("-", "");
  const profile = request.DeviceProfile ?? {};
  const limit = request.MaxStreamingBitrate ?? profile.MaxStreamingBitrate ?? DEFAULT_MAX_BITRATE;

  const sources = versions.map((version) => {
    const source = toMediaSource(media, external, version);
    // Without a source id Jellyfin ignores the requested tracks.
    const selection = request.MediaSourceId ? request : {};
    const audioIndex = selection.AudioStreamIndex ?? source.DefaultAudioStreamIndex;
    const { video, audio } = version.clip;
    const audioCodec = audio[audioIndex - 1]?.codec ?? "";
    const subtitles = source.MediaStreams.filter((stream) => stream.Type === "Subtitle");
    const subtitle = subtitles.find((stream) => stream.Index === selection.SubtitleStreamIndex);

    const deliveryOf = (stream: { IsTextSubtitleStream: boolean; Codec: string; IsExternal?: boolean }): string => {
      const formats = profile.SubtitleProfiles ?? [];
      const embedded = !stream.IsExternal && formats.some(({ Method, Format }) => Method === "Embed" && Format?.toLowerCase() === stream.Codec.toLowerCase());
      if (embedded) return "Embed";
      return stream.IsTextSubtitleStream && formats.some(({ Method }) => Method === "External") ? "External" : "Encode";
    };
    const rules = profile.DirectPlayProfiles ?? [];
    const byContainer = rules.filter((rule) => accepts(rule.Container, source.Container));
    const isSecondaryLimited = profile.CodecProfiles?.some(({ Conditions }) => Conditions?.some(({ Property }) => Property === "IsSecondaryAudio"));
    const reasons = [
      ...(source.Bitrate > limit ? ["ContainerBitrateExceedsLimit"] : []),
      ...(byContainer.length === 0 ? ["ContainerNotSupported"] : []),
      ...((byContainer.length > 0 ? byContainer : rules).some((rule) => accepts(rule.VideoCodec, video.codec)) ? [] : ["VideoCodecNotSupported"]),
      ...((byContainer.length > 0 ? byContainer : rules).some((rule) => accepts(rule.AudioCodec, audioCodec)) ? [] : ["AudioCodecNotSupported"]),
      ...(isSecondaryLimited && audioIndex !== source.DefaultAudioStreamIndex ? ["SecondaryAudioNotSupported"] : []),
      ...(subtitle && deliveryOf(subtitle) === "Encode" ? ["SubtitleCodecNotSupported"] : []),
    ];

    const target = profile.TranscodingProfiles?.[0];
    const container = target?.Container ?? "mp4";
    const transcodingUrl = `/videos/${item.id}/master.m3u8?&DeviceId=${deviceId}&MediaSourceId=${source.Id}&VideoCodec=${target?.VideoCodec ?? "h264"}`
      + `&AudioCodec=${target?.AudioCodec ?? "aac"}&AudioStreamIndex=${audioIndex}&VideoBitrate=${limit}&SegmentContainer=${container}`
      + (subtitle && deliveryOf(subtitle) === "Encode" ? `&SubtitleStreamIndex=${subtitle.Index}&SubtitleMethod=Encode` : "")
      + `&PlaySessionId=${playSessionId}&ApiKey=${token}&TranscodeReasons=${reasons.join(",")}`;

    return {
      ...source,
      MediaStreams: source.MediaStreams.map((stream) => {
        if (stream.Type !== "Subtitle") return stream;
        const method = deliveryOf(stream);
        const url = `/Videos/${item.id}/${source.Id}/Subtitles/${stream.Index}/0/Stream.vtt?ApiKey=${token}`;
        return { ...stream, DeliveryMethod: method, ...(method === "External" && { DeliveryUrl: url, IsExternalUrl: false }) };
      }),
      DefaultAudioStreamIndex: audioIndex,
      SupportsDirectPlay: reasons.length === 0,
      SupportsDirectStream: reasons.length === 0,
      ...(reasons.length > 0 && { TranscodingUrl: transcodingUrl, TranscodingSubProtocol: "hls", TranscodingContainer: container }),
    };
  });
  return { MediaSources: sources, PlaySessionId: playSessionId };
}
