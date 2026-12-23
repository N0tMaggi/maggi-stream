import type { AudioTrack, MediaVersion, PlaybackSource, SubtitleTrack } from "@maggi-stream/core";
import { matchesLanguage } from "../settings/languages.ts";

/** About half a minute. Jellyfin usually needs a few seconds to read the new file. */
export const RETRY_DELAYS_MS: readonly number[] = [1000, 1000, 2000, 2000, 3000, 3000, 4000, 4000, 5000, 5000];

const ITEM_ID = /^[0-9a-f-]{32,36}$/i;

/** Every version is an item of its own in Jellyfin, and subtitles belong to exactly one. */
export const subtitleOwner = ({ itemId, versionId }: PlaybackSource): string => (ITEM_ID.test(versionId) ? versionId : itemId);

const signature = ({ label, language, codec, isForced }: SubtitleTrack) => JSON.stringify([label, language, codec, isForced]);

/**
 * Finds the track that a download has added. Numbers are no help: Jellyfin sorts
 * separate files by name, so a new one can take over the number of another track.
 */
export function newSubtitle(
  before: readonly SubtitleTrack[], after: readonly SubtitleTrack[], language: string,
): SubtitleTrack | null {
  const known = before.map(signature);
  const added = after.filter((track) => {
    const index = known.indexOf(signature(track));
    if (index >= 0) known.splice(index, 1);
    return index < 0 && track.isExternal;
  });
  return added.find((track) => matchesLanguage(language, track.language)) ?? added[0] ?? null;
}

/** The number of the same audio track, which a new subtitle file can move as well. */
export function movedAudio(
  before: readonly AudioTrack[], after: readonly AudioTrack[], index: number | null,
): number | undefined {
  return after[before.findIndex((track) => track.index === index)]?.index;
}

function sleep(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const timer = setTimeout(done, ms);
    function done() {
      clearTimeout(timer);
      signal.removeEventListener("abort", done);
      resolve();
    }
    signal.addEventListener("abort", done);
  });
}

/** Asks until `find` succeeds. Resolves to `null` when the time is up or the signal fires. */
export async function waitForTrack(
  load: () => Promise<MediaVersion>, find: (version: MediaVersion) => SubtitleTrack | null, signal: AbortSignal,
): Promise<{ version: MediaVersion; track: SubtitleTrack } | null> {
  for (const delay of RETRY_DELAYS_MS) {
    await sleep(delay, signal);
    if (signal.aborted) return null;
    // A single failed request is only a missed attempt.
    const version = await load().catch(() => null);
    const track = version && find(version);
    if (track) return { version, track };
  }
  return null;
}
