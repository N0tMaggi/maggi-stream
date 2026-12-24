/** Jellyfin device profiles: what a player can decode, so that the server knows when to convert. */

export interface DirectPlayProfile {
  Type: "Video";
  Container: string;
  VideoCodec?: string;
  AudioCodec?: string;
}

export interface TranscodingProfile {
  Type: "Video";
  Context: "Streaming";
  Protocol: "hls";
  Container: "mp4" | "ts";
  VideoCodec: string;
  AudioCodec: string;
  MaxAudioChannels: string;
  MinSegments: number;
}

export interface ProfileCondition {
  Condition: "Equals" | "NotEquals" | "LessThanEqual" | "EqualsAny";
  Property: string;
  Value: string;
  IsRequired: boolean;
}

export interface CodecProfile {
  Type: "Video" | "VideoAudio";
  Codec?: string;
  Conditions: ProfileCondition[];
}

export interface SubtitleProfile {
  Format: string;
  Method: "External" | "Embed";
}

export interface DeviceProfile {
  Name: string;
  MaxStreamingBitrate: number;
  MaxStaticBitrate: number;
  DirectPlayProfiles: DirectPlayProfile[];
  TranscodingProfiles: TranscodingProfile[];
  CodecProfiles: CodecProfile[];
  SubtitleProfiles: SubtitleProfile[];
}

/** What `browserDeviceProfile` needs to know about the browser. */
export interface MediaProbe {
  /** `HTMLMediaElement.canPlayType` */
  canPlayType(type: string): string;
  /** `MediaSource.isTypeSupported`, or `null` without Media Source Extensions. */
  isTypeSupported: ((type: string) => boolean) | null;
  /** Whether HDR video looks right, on an HDR display or through tone mapping. Otherwise the server converts it. */
  hdr: boolean;
  /** Speakers to mix down to when audio has to be converted. */
  maxAudioChannels: number;
}

/** Jellyfin falls back to 8 Mbit/s when a profile has no limit. Stays within a 32 bit integer. */
const UNLIMITED_BITRATE = 1_000_000_000;

const MP4_VIDEO: Readonly<Record<string, string>> = {
  h264: 'video/mp4; codecs="avc1.640029"',
  hevc: 'video/mp4; codecs="hvc1.1.6.L120.B0"',
  av1: 'video/mp4; codecs="av01.0.08M.08"',
  vp9: 'video/mp4; codecs="vp09.00.40.08"',
};
const WEBM_VIDEO: Readonly<Record<string, string>> = {
  vp9: 'video/webm; codecs="vp9"',
  av1: 'video/webm; codecs="av01.0.08M.08"',
};
/** AAC comes first because the server converts to the first entry. */
const MP4_AUDIO: Readonly<Record<string, string>> = {
  aac: 'audio/mp4; codecs="mp4a.40.2"',
  eac3: 'audio/mp4; codecs="ec-3"',
  ac3: 'audio/mp4; codecs="ac-3"',
  opus: 'audio/mp4; codecs="opus"',
  flac: 'audio/mp4; codecs="flac"',
};
const WEBM_AUDIO: Readonly<Record<string, string>> = {
  opus: 'audio/webm; codecs="opus"',
  vorbis: 'audio/webm; codecs="vorbis"',
};

const condition = (
  Property: string, Condition: ProfileCondition["Condition"], Value: string | number,
): ProfileCondition => ({ Property, Condition, Value: String(Value), IsRequired: false });

const NOT_INTERLACED = condition("IsInterlaced", "NotEquals", "true");
const NOT_ANAMORPHIC = condition("IsAnamorphic", "NotEquals", "true");

export function browserDeviceProfile(probe: MediaProbe): DeviceProfile {
  const canPlay = (type: string): boolean => /^(probably|maybe)$/.test(probe.canPlayType(type));
  const canStream = probe.isTypeSupported ?? canPlay;
  const supported = (types: Readonly<Record<string, string>>, test: (type: string) => boolean): string =>
    Object.keys(types).filter((codec) => test(types[codec] ?? "")).join(",");
  const highest = (levels: readonly (readonly [number, string])[], fallback: number): number =>
    levels.find(([, type]) => canPlay(type))?.[0] ?? fallback;

  const hlsVideo = supported(MP4_VIDEO, canStream);
  const hlsAudio = supported(MP4_AUDIO, canStream);

  const mp4 = { VideoCodec: supported(MP4_VIDEO, canPlay), AudioCodec: supported(MP4_AUDIO, canPlay) };
  const webm = { VideoCodec: supported(WEBM_VIDEO, canPlay), AudioCodec: supported(WEBM_AUDIO, canPlay) };
  const directPlay = [
    { Container: "mp4,m4v", ...mp4 },
    ...(canPlay("video/x-matroska") ? [{ Container: "mkv", ...mp4 }] : []),
    { Container: "webm", ...webm },
  ]
    // Jellyfin reads an empty codec list as "supports everything".
    .filter((profile) => profile.VideoCodec && profile.AudioCodec)
    .map((profile): DirectPlayProfile => ({ Type: "Video", ...profile }));

  const h264Level = highest([
    [52, 'video/mp4; codecs="avc1.640034"'],
    [51, 'video/mp4; codecs="avc1.640033"'],
  ], 42);
  const hevcLevel = highest([
    [183, 'video/mp4; codecs="hvc1.2.4.L183.B0"'],
    [153, 'video/mp4; codecs="hvc1.2.4.L153.B0"'],
    [123, 'video/mp4; codecs="hvc1.2.4.L123.B0"'],
  ], 120);
  const hevcMain10 = canPlay('video/mp4; codecs="hvc1.2.4.L120.B0"');
  const ranges = condition("VideoRangeType", "EqualsAny", probe.hdr ? "SDR|HDR10|HDR10Plus|HLG" : "SDR");

  return {
    Name: "maggi-stream web",
    MaxStreamingBitrate: UNLIMITED_BITRATE,
    MaxStaticBitrate: UNLIMITED_BITRATE,
    DirectPlayProfiles: directPlay,
    // H.264 leads the list: the server converts to the first codec and copies any other listed one.
    TranscodingProfiles: [{
      Type: "Video",
      Context: "Streaming",
      Protocol: "hls",
      Container: "mp4",
      VideoCodec: hlsVideo || "h264",
      AudioCodec: hlsAudio || "aac",
      MaxAudioChannels: String(probe.maxAudioChannels),
      MinSegments: 1,
    }],
    CodecProfiles: [
      {
        Type: "Video", Codec: "h264",
        Conditions: [
          condition("VideoProfile", "EqualsAny", "high|main|baseline|constrained baseline"),
          condition("VideoLevel", "LessThanEqual", h264Level),
          condition("VideoRangeType", "EqualsAny", "SDR"),
          NOT_INTERLACED, NOT_ANAMORPHIC,
        ],
      },
      {
        Type: "Video", Codec: "hevc",
        Conditions: [
          condition("VideoProfile", "EqualsAny", hevcMain10 ? "main|main 10" : "main"),
          condition("VideoLevel", "LessThanEqual", hevcLevel),
          ranges, NOT_INTERLACED, NOT_ANAMORPHIC,
        ],
      },
      { Type: "Video", Codec: "av1", Conditions: [condition("VideoProfile", "EqualsAny", "main"), ranges, NOT_ANAMORPHIC] },
      { Type: "Video", Codec: "vp9", Conditions: [ranges] },
      // Browsers only play the first audio track of a file, any other one has to be remuxed.
      { Type: "VideoAudio", Conditions: [condition("IsSecondaryAudio", "Equals", "false")] },
    ],
    // Formats that are not listed, such as PGS, are burned in by the server.
    SubtitleProfiles: [{ Format: "vtt", Method: "External" }],
  };
}

/** What a conversion for mpv arrives in, and what fits into it. */
const MPV_STREAMS = {
  mp4: { VideoCodec: "hevc,h264,av1,vp9", AudioCodec: "aac,ac3,eac3,opus,flac" },
  ts: { VideoCodec: "hevc,h264", AudioCodec: "aac,ac3,eac3" },
} as const;

/**
 * mpv decodes practically everything, so conversion only happens to stay below a
 * bitrate limit. With FFmpeg 6.1, as in Ubuntu 24.04, mpv cannot start or seek
 * inside a playlist of MP4 files. There it needs "ts".
 */
export function mpvDeviceProfile(container: keyof typeof MPV_STREAMS = "mp4"): DeviceProfile {
  const text = ["srt", "subrip", "ass", "ssa", "vtt", "webvtt", "mov_text"];
  const graphics = ["pgssub", "dvdsub", "dvbsub"];
  return {
    Name: "maggi-stream mpv",
    MaxStreamingBitrate: UNLIMITED_BITRATE,
    MaxStaticBitrate: UNLIMITED_BITRATE,
    DirectPlayProfiles: [{ Type: "Video", Container: "" }],
    TranscodingProfiles: [{
      Type: "Video",
      Context: "Streaming",
      Protocol: "hls",
      Container: container,
      ...MPV_STREAMS[container],
      MaxAudioChannels: "8",
      MinSegments: 1,
    }],
    CodecProfiles: [],
    SubtitleProfiles: [
      ...[...text, ...graphics].map((Format): SubtitleProfile => ({ Format, Method: "Embed" })),
      ...["srt", "subrip", "ass", "ssa", "vtt"].map((Format): SubtitleProfile => ({ Format, Method: "External" })),
    ],
  };
}
