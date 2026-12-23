import type { MediaItem } from "@maggi-stream/core";

/** `1:02:03`, or `2:03` below an hour. */
export function formatTime(seconds: number): string {
  const total = Math.max(0, Math.floor(Number.isFinite(seconds) ? seconds : 0));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const rest = String(total % 60).padStart(2, "0");
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}:${rest}` : `${minutes}:${rest}`;
}

/** `2 h 14 min`. */
export function formatRuntime(seconds: number): string {
  const minutes = Math.max(1, Math.round(seconds / 60));
  if (minutes < 60) return `${minutes} min`;
  return minutes % 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min` : `${minutes / 60} h`;
}

export function formatBitrate(bitsPerSecond: number): string {
  const megabits = bitsPerSecond / 1_000_000;
  return megabits >= 1 ? `${Number(megabits.toFixed(megabits < 10 ? 1 : 0))} Mbps` : `${Math.round(bitsPerSecond / 1000)} kbps`;
}

export function formatSize(bytes: number): string {
  const gigabytes = bytes / 1024 ** 3;
  return gigabytes >= 1 ? `${gigabytes.toFixed(1)} GB` : `${Math.round(bytes / 1024 ** 2)} MB`;
}

/** Jellyfin names every container a demuxer covers, such as `mov,mp4,m4a,3gp`. */
export function formatContainer(container: string): string {
  const names = container.split(",");
  return (names.includes("mp4") ? "mp4" : (names[0] ?? container)).toUpperCase();
}

/** `S2 E5`, or an empty string for anything that is not an episode. */
export function episodeCode(item: MediaItem): string {
  if (item.kind !== "episode" || item.episodeNumber === null) return "";
  return item.seasonNumber === null ? `E${item.episodeNumber}` : `S${item.seasonNumber} E${item.episodeNumber}`;
}
