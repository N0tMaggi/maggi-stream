/**
 * Creates test clips in demo/media (ignored by git).
 * Usage: node demo/make-media.ts [film file] [start seconds]
 */
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const out = join(import.meta.dirname, "media");
mkdirSync(join(out, "hls"), { recursive: true });

const ffmpeg = (...args: string[]): void => {
  // ffmpeg writes the HLS init segment into the working directory.
  execFileSync("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y", ...args], { stdio: "inherit", cwd: join(out, "hls") });
};
const tone = ["-f", "lavfi", "-i", "sine=frequency=330:sample_rate=48000"];
const lavfi = (graph: string): string[] => ["-f", "lavfi", "-i", graph];
const bt709 = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"];
const h264 = ["-c:v", "libx264", "-pix_fmt", "yuv420p", "-g", "48", ...bt709];
const audio = ["-c:a", "aac", "-b:a", "96k", "-shortest", "-movflags", "+faststart"];
const toBt709 = "scale=out_color_matrix=bt709:out_range=tv,setparams=color_primaries=bt709:color_trc=bt709";

ffmpeg(...lavfi("testsrc2=size=1280x720:rate=24:duration=20"), ...tone, "-vf", toBt709, ...h264, "-crf", "12", ...audio, join(out, "pattern-720.mp4"));
// Shapes for the picture format: old television, wide cinema, bars inside the file, pixels that are not square.
const shape = (size: string, filter: string, name: string): void =>
  ffmpeg(...lavfi(`testsrc2=size=${size}:rate=24:duration=20`), ...tone, "-vf", `${filter}${toBt709}`, ...h264, "-crf", "16", ...audio, join(out, name));
shape("960x720", "", "shape-4x3.mp4");
shape("1280x536", "", "shape-239.mp4");
shape("1280x536", "pad=1280:720:0:92,", "shape-239-bars.mp4");
shape("720x576", "setsar=64/45,", "shape-anamorphic.mp4");
ffmpeg(...lavfi("smptehdbars=size=1280x720:rate=24:duration=10"), ...tone, "-vf", toBt709, ...h264, "-crf", "4", ...audio, join(out, "bars-720.mp4"));
ffmpeg(...lavfi("gradients=size=1280x720:rate=24:duration=10:c0=0x05060a:c1=0x2a3550:nb_colors=2:speed=0.005"), ...tone, "-vf", toBt709, ...h264, "-crf", "42", ...audio, join(out, "gradient-720.mp4"));
ffmpeg(...lavfi("testsrc2=size=1280x720:rate=24:duration=6"), "-vf", "zscale=t=smpte2084:p=2020:m=2020_ncl:tin=709:pin=709:min=709,format=yuv420p10le", "-c:v", "libx265", "-x265-params", "log-level=error:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc", "-tag:v", "hvc1", "-crf", "20", join(out, "hdr-720.mp4"));
ffmpeg("-i", join(out, "pattern-720.mp4"), "-c", "copy", "-hls_time", "4", "-hls_playlist_type", "vod", "-hls_segment_type", "fmp4", "index.m3u8");

const [filmPath, start = "600"] = process.argv.slice(2);
if (filmPath) {
  const film = resolve(filmPath);
  const cut = ["-ss", start, "-t", "30", "-i", film, "-map", "0:v:0", "-map", "0:a:0"];
  ffmpeg(...cut, "-vf", "scale=-2:720", ...h264, "-crf", "14", ...audio, join(out, "film-720.mp4"));
  ffmpeg(...cut, "-vf", "scale=-2:720", ...h264, "-b:v", "350k", ...audio, join(out, "film-720-low.mp4"));
  // Without the codec's own deblocking, like many old files.
  ffmpeg(...cut, "-vf", "scale=-2:720", ...h264, "-x264-params", "no-deblock=1", "-crf", "34", ...audio, join(out, "film-720-blocky.mp4"));
}

writeFileSync(join(out, "subtitles.vtt"), `WEBVTT

00:00:00.500 --> 00:00:08.000
Subtitles sit <i>above</i> the canvas
and may have two lines.

00:00:02.000 --> 00:00:06.000 line:5% align:start
A positioned cue

00:00:08.500 --> 00:00:30.000
Second cue
`);
