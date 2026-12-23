import type { MediaProbe } from "./device-profile.ts";

interface ClientHints {
  mobile: boolean;
  brands: readonly { brand: string }[];
}

/** Desktop Chromium converts HDR for SDR displays, other browsers show washed out colors. */
function hasToneMapping(): boolean {
  const hints = (navigator as Navigator & { userAgentData?: ClientHints }).userAgentData;
  return hints !== undefined && !hints.mobile && hints.brands.some(({ brand }) => brand === "Chromium");
}

/** Reads the capabilities of the current browser. */
export function browserMediaProbe(): MediaProbe {
  const video = document.createElement("video");
  return {
    canPlayType: (type) => video.canPlayType(type),
    isTypeSupported: typeof MediaSource === "undefined" ? null : (type) => MediaSource.isTypeSupported(type),
    hdr: matchMedia("(dynamic-range: high)").matches || hasToneMapping(),
    maxAudioChannels: 2,
  };
}
