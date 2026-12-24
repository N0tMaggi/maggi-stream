import { resolutionName, type PictureSize } from "@maggi-stream/core";
import { useLocale } from "../../i18n/locale.ts";
import type { Texts } from "../../i18n/en.ts";

/** `720p → 1440p`, or that nothing is upscaled, and the same as a sentence. */
export function pictureSizeTexts({ source, calculated, scale }: PictureSize, t: Texts): { short: string; long: string } {
  const film = resolutionName(source);
  if (!calculated || Math.abs(scale - 1) < 0.01) {
    return { short: t.picture.originalSize(film), long: t.picture.originalSizeHelp(film) };
  }
  const target = resolutionName(calculated);
  return { short: t.picture.calculatedSize(film, target), long: t.picture.calculatedSizeHelp(film, target) };
}

/** What comes in and what the picture is calculated to right now. */
export function PictureSizeText({ picture }: { picture: PictureSize }) {
  const { t } = useLocale();
  const { short, long } = pictureSizeTexts(picture, t);
  return (
    <span title={long} className="text-xs whitespace-nowrap text-muted tabular-nums">
      <span aria-hidden>{short}</span>
      <span className="sr-only">{long}</span>
    </span>
  );
}
