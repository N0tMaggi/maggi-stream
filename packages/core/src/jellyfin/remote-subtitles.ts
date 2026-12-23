import type { RemoteSubtitle } from "../media.ts";
import type { RemoteSubtitleDto } from "./dto.ts";

/**
 * Jellyfin puts the hash of the provider name in front, the rest is up to the
 * provider. Both proxies refuse anything else, so such entries could not be downloaded.
 */
const SUBTITLE_ID = /^[0-9a-f]{32}_[0-9a-z._~-]{1,512}$/i;

function toRemoteSubtitle(dto: RemoteSubtitleDto): RemoteSubtitle | null {
  if (!dto.Id || !SUBTITLE_ID.test(dto.Id)) return null;
  const provider = dto.ProviderName ?? "";
  return {
    id: dto.Id,
    name: dto.Name?.trim() || provider,
    provider,
    format: dto.Format || null,
    downloads: dto.DownloadCount ?? null,
    // Providers send 0 for "not rated".
    rating: dto.CommunityRating || null,
    isHashMatch: dto.IsHashMatch ?? false,
    isHearingImpaired: dto.HearingImpaired ?? false,
    isForced: dto.Forced ?? false,
    isMachineTranslated: Boolean(dto.MachineTranslated || dto.AiTranslated),
  };
}

/** Fitting timing counts most, then complete subtitles by people, then popularity. */
function compare(a: RemoteSubtitle, b: RemoteSubtitle): number {
  return Number(b.isHashMatch) - Number(a.isHashMatch)
    || Number(a.isMachineTranslated) - Number(b.isMachineTranslated)
    || Number(a.isForced) - Number(b.isForced)
    || (b.downloads ?? 0) - (a.downloads ?? 0)
    || (b.rating ?? 0) - (a.rating ?? 0);
}

export function toRemoteSubtitles(dtos: readonly RemoteSubtitleDto[] | null | undefined): RemoteSubtitle[] {
  return (dtos ?? []).flatMap((dto) => toRemoteSubtitle(dto) ?? []).sort(compare);
}
