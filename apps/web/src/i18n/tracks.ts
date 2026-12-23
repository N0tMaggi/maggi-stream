import type { AudioTrack, SubtitleTrack } from "@maggi-stream/core";
import type { Locale } from "./locale.ts";

/** The name from Jellyfin, or the best description there is without one. */
export function trackLabel({ label, language, index }: AudioTrack | SubtitleTrack, { t, format }: Locale): string {
  return label || (language ? format.languageName(language) : t.detail.track(index));
}
