import type { MediaItem } from "@maggi-stream/core";

/** Collections and folders open as a grid, everything else as a detail page. */
export function itemPath(item: MediaItem): string {
  if (item.kind === "collection" || item.kind === "folder") return `/library/${encodeURIComponent(item.id)}`;
  if (item.kind === "season" && item.seriesId) {
    return `/item/${encodeURIComponent(item.seriesId)}?season=${encodeURIComponent(item.id)}`;
  }
  return `/item/${encodeURIComponent(item.id)}`;
}

export function playPath(itemId: string, options: { versionId?: string; fromStart?: boolean } = {}): string {
  const params = new URLSearchParams();
  if (options.versionId) params.set("version", options.versionId);
  if (options.fromStart) params.set("start", "0");
  const query = params.toString();
  return `/play/${encodeURIComponent(itemId)}${query ? `?${query}` : ""}`;
}
