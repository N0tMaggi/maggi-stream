import type { MediaItemDetails, MediaVersion, PlaybackRequest } from "@maggi-stream/core";
import { matchesLanguage } from "../settings/languages.ts";
import type { PlaybackDefaults } from "../settings/schema.ts";

interface Choice {
  versionId?: string | null;
  startSeconds?: number | null;
}

/** Audio and subtitle track according to the preferred languages. */
export function preferredTracks(
  version: MediaVersion, { audioLanguage, subtitleLanguage }: PlaybackDefaults,
): Pick<PlaybackRequest, "audioIndex" | "subtitleIndex"> {
  const tracks: Pick<PlaybackRequest, "audioIndex" | "subtitleIndex"> = {};
  const audio = audioLanguage && version.audio.find((track) => matchesLanguage(audioLanguage, track.language));
  if (audio) tracks.audioIndex = audio.index;
  if (subtitleLanguage === "off") {
    tracks.subtitleIndex = null;
  } else if (subtitleLanguage) {
    const matches = version.subtitles.filter((track) => matchesLanguage(subtitleLanguage, track.language) && !track.isForced);
    // Text tracks need no conversion on the server.
    const subtitle = matches.find((track) => track.isText) ?? matches[0];
    if (subtitle) tracks.subtitleIndex = subtitle.index;
  }
  return tracks;
}

export function startRequest(item: MediaItemDetails, choice: Choice, defaults: PlaybackDefaults): PlaybackRequest {
  const version = item.versions.find(({ id }) => id === choice.versionId) ?? item.versions[0];
  return {
    itemId: item.id,
    startSeconds: choice.startSeconds ?? item.positionSeconds,
    ...(version && { versionId: version.id, ...preferredTracks(version, defaults) }),
    ...(defaults.maxBitrate !== null && { maxBitrate: defaults.maxBitrate }),
  };
}
