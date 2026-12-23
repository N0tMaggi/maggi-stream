import type { MediaItem } from "@maggi-stream/core";
import type { Texts } from "../i18n/en.ts";

/** `1:02:03`, or `2:03` below an hour. */
export function formatTime(seconds: number): string {
  const total = Math.max(0, Math.floor(Number.isFinite(seconds) ? seconds : 0));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const rest = String(total % 60).padStart(2, "0");
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}:${rest}` : `${minutes}:${rest}`;
}

/** Jellyfin names every container a demuxer covers, such as `mov,mp4,m4a,3gp`. */
export function formatContainer(container: string): string {
  const names = container.split(",");
  return (names.includes("mp4") ? "mp4" : (names[0] ?? container)).toUpperCase();
}

/** `S2 E5`, or an empty string for anything that is not an episode. */
export function episodeCode(item: MediaItem, { media }: Texts): string {
  if (item.kind !== "episode" || item.episodeNumber === null) return "";
  return media.episodeCode(item.seasonNumber, item.episodeNumber);
}
