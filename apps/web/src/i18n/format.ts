import type { Language } from "@maggi-stream/core";

const BITRATE_UNITS: Record<Language, { mega: string; kilo: string }> = {
  en: { mega: "Mbps", kilo: "kbps" },
  de: { mega: "Mbit/s", kilo: "kbit/s" },
};

/** Values as people write them in one language. */
export function createFormat(language: Language) {
  const plain = new Intl.NumberFormat(language, { maximumFractionDigits: 3, useGrouping: false });
  const oneDecimal = new Intl.NumberFormat(language, { maximumFractionDigits: 1 });
  const fixed = new Intl.NumberFormat(language, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const whole = new Intl.NumberFormat(language, { maximumFractionDigits: 0 });
  const grouped = new Intl.NumberFormat(language);
  const percent = new Intl.NumberFormat(language, { style: "percent" });
  const unit = (name: string, maximumFractionDigits = 0) =>
    new Intl.NumberFormat(language, { style: "unit", unit: name, unitDisplay: "short", maximumFractionDigits });
  const hours = unit("hour");
  const minutes = unit("minute");
  const gigabytes = unit("gigabyte", 1);
  const megabytes = unit("megabyte");
  const milliseconds = unit("millisecond", 1);
  const languages = new Intl.DisplayNames(language, { type: "language" });

  return {
    /** `1.25`, without separators for thousands, so that it can also be typed. */
    number: (value: number) => plain.format(value),
    /** `48,210`. */
    count: (value: number) => grouped.format(value),
    /** `7.0`. */
    rating: (value: number) => fixed.format(value),
    /** `34%`, from a share between 0 and 1. */
    percent: (share: number) => percent.format(share),

    /** `2 hr 14 min`. */
    runtime(seconds: number): string {
      const total = Math.max(1, Math.round(seconds / 60));
      const parts = [
        ...(total >= 60 ? [hours.format(Math.floor(total / 60))] : []),
        ...(total % 60 ? [minutes.format(total % 60)] : []),
      ];
      return parts.join(" ");
    },

    bitrate(bitsPerSecond: number): string {
      const megabits = bitsPerSecond / 1_000_000;
      const { mega, kilo } = BITRATE_UNITS[language];
      if (megabits < 1) return `${whole.format(bitsPerSecond / 1000)} ${kilo}`;
      return `${(megabits < 10 ? oneDecimal : whole).format(megabits)} ${mega}`;
    },

    size(bytes: number): string {
      const count = bytes / 1024 ** 3;
      return count >= 1 ? gigabytes.format(count) : megabytes.format(bytes / 1024 ** 2);
    },

    milliseconds: (value: number) => milliseconds.format(value),

    /** `German` for `ger`, `deu` or `de`. Unknown tags stay as they are. */
    languageName(tag: string): string {
      try {
        return languages.of(tag) ?? tag;
      } catch {
        return tag;
      }
    },
  };
}

export type Format = ReturnType<typeof createFormat>;
