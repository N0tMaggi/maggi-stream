import type { MediaItem } from "@maggi-stream/core";
import { Play } from "lucide-react";
import { Link } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { episodeCode } from "../../lib/format.ts";
import { MediaImage } from "./MediaImage.tsx";
import { itemPath, playPath } from "./links.ts";
import { ProgressLine } from "./ProgressLine.tsx";

/** Landscape card. The picture plays, the title opens the details. */
export function WideCard({ item }: { item: MediaItem }) {
  const { t, format } = useLocale();
  const isEpisode = item.kind === "episode";
  const runtime = item.runtimeSeconds ? format.runtime(item.runtimeSeconds - item.positionSeconds) : null;
  return (
    <article className="min-w-0">
      <Link to={playPath(item.id)} aria-label={t.media.playTitle(item.title)} className="group relative block overflow-hidden rounded-lg border border-line hover:border-border">
        <MediaImage item={item} kinds={["thumb", "backdrop", "poster"]} width={480} className="aspect-video w-full" />
        <span className="absolute bottom-2 left-2 grid size-9 place-items-center rounded-full bg-bg/85 group-hover:bg-accent group-hover:text-on-accent">
          <Play aria-hidden className="size-4 fill-current" />
        </span>
      </Link>
      {item.progress > 0 && (
        <div className="mt-2">
          <ProgressLine value={item.progress} />
        </div>
      )}
      <Link to={itemPath(item)} className="mt-2 block truncate rounded text-sm font-medium hover:underline">
        {isEpisode ? item.seriesTitle : item.title}
      </Link>
      <p className="truncate text-xs text-muted">
        {isEpisode ? `${episodeCode(item, t)} ${item.title}` : runtime && (item.progress > 0 ? t.media.timeLeft(runtime) : runtime)}
      </p>
    </article>
  );
}
