import type { MediaItem } from "@maggi-stream/core";
import { Play } from "lucide-react";
import { useLocale } from "../../i18n/locale.ts";
import { episodeCode } from "../../lib/format.ts";
import { ButtonLink } from "../../ui/Button.tsx";
import { MediaImage } from "../media/MediaImage.tsx";
import { itemPath, playPath } from "../media/links.ts";
import { ProgressLine } from "../media/ProgressLine.tsx";

/** The title that was watched last. */
export function ContinueLead({ item }: { item: MediaItem }) {
  const { t, format } = useLocale();
  const isEpisode = item.kind === "episode";
  return (
    <section aria-label={t.home.continueWatching} className="flex overflow-hidden rounded-xl border border-line bg-surface max-md:flex-col-reverse">
      <div className="flex min-w-0 flex-1 flex-col justify-center gap-3 p-5 md:p-8">
        <div>
          <h2 className="text-2xl font-semibold tracking-tight text-balance">{isEpisode ? item.seriesTitle : item.title}</h2>
          {isEpisode && <p className="mt-1 text-sm text-muted">{`${episodeCode(item, t)} ${item.title}`}</p>}
        </div>
        {item.overview && <p className="line-clamp-2 max-w-prose text-sm text-muted">{item.overview}</p>}
        <div className="max-w-sm">
          <ProgressLine value={item.progress} />
          {item.runtimeSeconds && (
            <p className="mt-2 text-xs text-muted">{t.media.timeLeft(format.runtime(item.runtimeSeconds - item.positionSeconds))}</p>
          )}
        </div>
        <div className="mt-1 flex flex-wrap gap-2">
          <ButtonLink to={playPath(item.id)} variant="primary"><Play className="fill-current" />{t.media.resume}</ButtonLink>
          <ButtonLink to={itemPath(item)}>{t.media.details}</ButtonLink>
        </div>
      </div>
      <MediaImage item={item} kinds={["backdrop", "thumb"]} width={960} eager className="aspect-video w-full md:h-72 md:w-auto" />
    </section>
  );
}
