/** Offered bitrate limits in bits per second. */
const BITRATES = [40_000_000, 20_000_000, 12_000_000, 8_000_000, 4_000_000, 2_000_000, 1_000_000];

export interface QualityOption {
  value: string;
  label: string;
}

export const ORIGINAL_QUALITY = "original";

export const QUALITY_OPTIONS: readonly QualityOption[] = [
  { value: ORIGINAL_QUALITY, label: "Original quality" },
  ...BITRATES.map((bitrate) => ({ value: String(bitrate), label: `Up to ${bitrate / 1_000_000} Mbps` })),
];

export const qualityValue = (maxBitrate: number | null): string =>
  maxBitrate === null ? ORIGINAL_QUALITY : String(maxBitrate);

export const qualityBitrate = (value: string): number | null => (value === ORIGINAL_QUALITY ? null : Number(value));
