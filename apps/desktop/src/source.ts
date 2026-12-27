import type { PlaybackSource } from "@maggi-stream/core";

export type SubtitleSource = { type: "off" } | { type: "embedded"; position: number } | { type: "external"; url: string };

/** Matches `Source` in `src-tauri/src/commands/player.rs`. */
export interface MpvSource {
  itemId: string;
  /** Set when the server would send the original file as it is. */
  original: { versionId: string; sizeBytes: number | null } | null;
  url: string;
  startSeconds: number;
  audio: number | null;
  subtitles: SubtitleSource;
}

/** mpv counts the tracks of a file per type, Jellyfin numbers all streams including separate files. */
export function positionInFile(tracks: readonly { index: number; isExternal: boolean }[], index: number | null): number | null {
  const position = tracks.filter(({ isExternal }) => !isExternal).findIndex((track) => track.index === index);
  return position < 0 ? null : position;
}

function toSubtitles({ method, version, subtitleIndex, subtitleUrl }: PlaybackSource): SubtitleSource {
  if (subtitleUrl) return { type: "external", url: subtitleUrl };
  if (subtitleIndex === null) return { type: "off" };
  // A converted stream holds at most the chosen track.
  const position = method === "direct" ? positionInFile(version.subtitles, subtitleIndex) : 0;
  return position === null ? { type: "off" } : { type: "embedded", position };
}

export function toMpvSource(source: PlaybackSource): MpvSource {
  const { itemId, versionId, version } = source;
  return {
    itemId,
    original: source.method === "direct" ? { versionId, sizeBytes: version.sizeBytes } : null,
    url: source.url,
    startSeconds: source.startSeconds,
    audio: source.method === "direct" ? positionInFile(source.version.audio, source.audioIndex) : null,
    subtitles: toSubtitles(source),
  };
}
