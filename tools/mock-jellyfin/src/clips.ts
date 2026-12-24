/** Test clips and the ffmpeg commands that create them. */

export interface AudioStream {
  codec: "aac" | "ac3" | "opus";
  language: string;
  title: string;
  channels: number;
  /** Tone in Hz, different per track so that switching is audible. */
  tone: number;
}

export interface SubtitleStream {
  codec: "subrip" | "PGSSUB";
  language: string;
  title: string;
}

export interface Clip {
  name: string;
  file: string;
  container: string;
  seconds: number;
  frameRate: number;
  width: number;
  height: number;
  video: { codec: "h264" | "hevc" | "vp9"; profile: string; level: number; bitDepth: number };
  audio: AudioStream[];
  subtitles: SubtitleStream[];
  scene: string;
  encoder: string[];
}

const ENGLISH: AudioStream = { codec: "aac", language: "eng", title: "English", channels: 2, tone: 330 };
const GERMAN: AudioStream = { codec: "aac", language: "ger", title: "German", channels: 2, tone: 440 };
const TEXT_SUBTITLES: SubtitleStream[] = [
  { codec: "subrip", language: "eng", title: "English" },
  { codec: "subrip", language: "ger", title: "German" },
];

/** Moving detail over soft gradients: shows blocking, banding and lost edges alike. */
const landscape = (size: string, rate: number): string =>
  `gradients=s=${size}:r=${rate}:c0=0x0d0d0d:c1=0x5a4a10:c2=0x1c1c1c:c3=0xffd522:n=4:speed=0.008[base];`
  + `mandelbrot=s=${size}:r=${rate}:start_scale=2.4:end_scale=0.02:end_pts=1600:inner=black[detail];`
  + "[base][detail]blend=all_mode=softlight,format=yuv420p";
const chart = (size: string, rate: number): string => `testsrc2=s=${size}:r=${rate},format=yuv420p`;

export const CLIPS = {
  /** Like a badly compressed film from a small library. */
  lowBitrate: {
    name: "Low bitrate 534p", file: "low-bitrate-534p.mp4", container: "mov,mp4,m4a,3gp,3g2,mj2",
    seconds: 90, frameRate: 24, width: 1280, height: 534,
    video: { codec: "h264", profile: "High", level: 31, bitDepth: 8 },
    audio: [ENGLISH], subtitles: TEXT_SUBTITLES,
    scene: landscape("1280x534", 24),
    encoder: ["-c:v", "libx264", "-preset", "veryfast", "-crf", "40", "-maxrate", "350k", "-bufsize", "700k"],
  },
  /** Two audio tracks: the second one forces a remux in browsers. */
  fullHd: {
    name: "1080p", file: "full-hd.mp4", container: "mov,mp4,m4a,3gp,3g2,mj2",
    seconds: 60, frameRate: 24, width: 1920, height: 1080,
    video: { codec: "h264", profile: "High", level: 40, bitDepth: 8 },
    audio: [ENGLISH, GERMAN], subtitles: [...TEXT_SUBTITLES, { codec: "PGSSUB", language: "eng", title: "English (image)" }],
    scene: landscape("1920x1080", 24),
    encoder: ["-c:v", "libx264", "-preset", "veryfast", "-b:v", "5M"],
  },
  chart: {
    name: "720p", file: "chart-720p.mp4", container: "mov,mp4,m4a,3gp,3g2,mj2",
    seconds: 45, frameRate: 25, width: 1280, height: 720,
    video: { codec: "h264", profile: "High", level: 31, bitDepth: 8 },
    audio: [ENGLISH, GERMAN], subtitles: TEXT_SUBTITLES,
    scene: chart("1280x720", 25),
    encoder: ["-c:v", "libx264", "-preset", "veryfast", "-b:v", "2M"],
  },
  /** The shape of old television, to try the picture format. */
  classic: {
    name: "4:3", file: "classic-4x3.mp4", container: "mov,mp4,m4a,3gp,3g2,mj2",
    seconds: 45, frameRate: 25, width: 960, height: 720,
    video: { codec: "h264", profile: "High", level: 31, bitDepth: 8 },
    audio: [ENGLISH], subtitles: TEXT_SUBTITLES,
    scene: chart("960x720", 25),
    encoder: ["-c:v", "libx264", "-preset", "veryfast", "-b:v", "2M"],
  },
  /** Browsers cannot open this container and audio, so it always goes through HLS. */
  hevc: {
    name: "1080p HEVC", file: "hevc-1080p.mkv", container: "mkv",
    seconds: 45, frameRate: 24, width: 1920, height: 1080,
    video: { codec: "hevc", profile: "Main 10", level: 120, bitDepth: 10 },
    audio: [{ codec: "ac3", language: "eng", title: "English 5.1", channels: 6, tone: 220 }], subtitles: [],
    scene: landscape("1920x1080", 24).replace(/yuv420p$/, "yuv420p10le"),
    encoder: ["-c:v", "libx265", "-preset", "ultrafast", "-crf", "26", "-x265-params", "log-level=error"],
  },
} satisfies Record<string, Clip>;

const AUDIO_ENCODER = { aac: "aac", ac3: "ac3", opus: "libopus" } as const;

export function clipCommand(clip: Clip, output: string): string[] {
  return [
    "-f", "lavfi", "-i", clip.scene,
    ...clip.audio.flatMap(({ tone }) => ["-f", "lavfi", "-i", `sine=f=${tone}:beep_factor=3:r=48000,volume=0.25`]),
    "-map", "0:v", ...clip.audio.flatMap((_, index) => ["-map", `${index + 1}:a`]),
    "-t", String(clip.seconds),
    ...clip.encoder,
    ...clip.audio.flatMap(({ codec, channels, language, title }, index) => [
      `-c:a:${index}`, AUDIO_ENCODER[codec], `-ac:a:${index}`, String(channels),
      `-metadata:s:a:${index}`, `language=${language}`, `-metadata:s:a:${index}`, `title=${title}`,
    ]),
    "-movflags", "+faststart",
    output,
  ];
}

export const SEGMENT_SECONDS = 3;

/** Writes `-1.mp4` (header) and `0.mp4`, `1.mp4`, ... just like Jellyfin names them. */
export type SegmentContainer = "mp4" | "ts";

export function hlsCommand(clip: Clip, input: string, audioOrdinal: number, videoBitrate: number, container: SegmentContainer): string[] {
  return [
    "-i", input, "-map", "0:v:0", "-map", `0:a:${audioOrdinal}`,
    "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
    "-b:v", String(videoBitrate), "-maxrate", String(videoBitrate), "-bufsize", String(videoBitrate * 2),
    "-force_key_frames", `expr:gte(t,n_forced*${SEGMENT_SECONDS})`, "-sc_threshold", "0",
    "-c:a", "aac", "-ac", "2",
    "-f", "hls", "-hls_time", String(SEGMENT_SECONDS), "-hls_playlist_type", "vod", 
    ...(container === "mp4" ? ["-hls_segment_type", "fmp4", "-hls_fmp4_init_filename", "-1.mp4"] : []),
    "-hls_segment_filename", `%d.${container}`, "index.m3u8",
  ];
}
