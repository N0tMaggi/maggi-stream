import type { Locale } from "../../i18n/locale.ts";

/** Offered bitrate limits in bits per second. */
const BITRATES = [40_000_000, 20_000_000, 12_000_000, 8_000_000, 4_000_000, 2_000_000, 1_000_000];

export interface QualityOption {
  value: string;
  label: string;
}

export const ORIGINAL_QUALITY = "original";

export const qualityOptions = ({ t, format }: Locale): QualityOption[] => [
  { value: ORIGINAL_QUALITY, label: t.settings.originalQuality },
  ...BITRATES.map((bitrate) => ({ value: String(bitrate), label: t.settings.upTo(format.bitrate(bitrate)) })),
];

export const qualityValue = (maxBitrate: number | null): string =>
  maxBitrate === null ? ORIGINAL_QUALITY : String(maxBitrate);

export const qualityBitrate = (value: string): number | null => (value === ORIGINAL_QUALITY ? null : Number(value));
