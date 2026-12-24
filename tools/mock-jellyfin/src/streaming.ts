import { createReadStream } from "node:fs";
import { access, stat } from "node:fs/promises";
import type { IncomingMessage, ServerResponse } from "node:http";
import { join } from "node:path";
import { pipeline } from "node:stream/promises";
import { SEGMENT_SECONDS } from "./clips.ts";
import type { Clip, SegmentContainer } from "./clips.ts";
import { TICKS } from "./dto.ts";
import type { MediaStore } from "./media-store.ts";
import type { Parameters } from "./parameters.ts";

/** Sends a file, or the requested byte range of it. */
export async function sendFile(request: IncomingMessage, response: ServerResponse, path: string, type: string): Promise<void> {
  const { size, mtime } = await stat(path);
  const range = /^bytes=(\d*)-(\d*)$/.exec(request.headers.range ?? "");
  const [, first = "", last = ""] = range ?? [];
  const start = range ? (first ? Number(first) : Math.max(0, size - Number(last))) : 0;
  const end = range && first && last ? Math.min(Number(last), size - 1) : size - 1;
  if (start > end) {
    response.writeHead(416, { "Content-Range": `bytes */${size}` }).end();
    return;
  }
  response.writeHead(range ? 206 : 200, {
    "Content-Type": type, "Content-Length": end - start + 1, "Accept-Ranges": "bytes", "Last-Modified": mtime.toUTCString(),
    ...(range && { "Content-Range": `bytes ${start}-${end}/${size}` }),
  });
  if (request.method === "HEAD") {
    response.end();
    return;
  }
  // Players abandon downloads all the time, which is not an error.
  await pipeline(createReadStream(path, { start, end }), response).catch(() => undefined);
}

export function masterPlaylist(clip: Clip, search: string, parameters: Parameters): string {
  const bandwidth = Math.min(Number(parameters.get("VideoBitrate") ?? 0) || 8_000_000, 8_000_000);
  return `#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=${bandwidth},RESOLUTION=${clip.width}x${clip.height},FRAME-RATE=${clip.frameRate}\nmain.m3u8${search}\n`;
}

/** Always covers the whole title, like Jellyfin's playlists. */
export function mainPlaylist(clip: Clip, search: string, container: SegmentContainer): string {
  const segments = Array.from({ length: Math.ceil(clip.seconds / SEGMENT_SECONDS) }, (_, index) => {
    const length = Math.min(SEGMENT_SECONDS, clip.seconds - index * SEGMENT_SECONDS);
    const position = `&runtimeTicks=${index * SEGMENT_SECONDS * TICKS}&actualSegmentLengthTicks=${length * TICKS}`;
    return `#EXTINF:${length.toFixed(6)}, nodesc\nhls1/main/${index}.${container}${search}${position}`;
  });
  return [
    "#EXTM3U", "#EXT-X-PLAYLIST-TYPE:VOD", "#EXT-X-VERSION:7", `#EXT-X-TARGETDURATION:${SEGMENT_SECONDS}`, "#EXT-X-MEDIA-SEQUENCE:0",
    ...(container === "mp4" ? [`#EXT-X-MAP:URI="hls1/main/-1.mp4${search}&runtimeTicks=0&actualSegmentLengthTicks=0"`] : []),
    ...segments, "#EXT-X-ENDLIST", "",
  ].join("\n");
}

/** Returns the path of one segment, or `null` if the number is out of range. */
export async function segmentPath(media: MediaStore, clip: Clip, segment: string, container: SegmentContainer, parameters: Parameters): Promise<string | null> {
  const audioOrdinal = Math.max(0, Number(parameters.get("AudioStreamIndex") ?? 1) - 1);
  if (audioOrdinal >= clip.audio.length) return null;
  const folder = await media.hls(clip, audioOrdinal, Number(parameters.get("VideoBitrate") ?? 0), container);
  const path = join(folder, `${segment}.${container}`);
  return access(path).then(() => path, () => null);
}
