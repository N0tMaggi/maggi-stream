import type { MediaItem } from "@maggi-stream/core";
import { Check, Heart } from "lucide-react";
import { Link } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { MediaImage } from "./MediaImage.tsx";
import { itemPath } from "./links.ts";
import { ProgressLine } from "./ProgressLine.tsx";

function Badge({ item }: { item: MediaItem }) {
  const { t } = useLocale();
  if (item.played) {
    return (
      <span className="absolute top-2 right-2 grid size-6 place-items-center rounded-full bg-bg/85">
        <Check aria-label={t.media.played} className="size-3.5" />
      </span>
    );
  }
  if (item.unplayedCount > 0) {
    return (
      <span className="absolute top-2 right-2 rounded-full bg-bg/85 px-2 py-0.5 text-xs font-medium tabular-nums">
        <span aria-hidden>{item.unplayedCount}</span>
        <span className="sr-only">{t.media.unplayedCount(item.unplayedCount)}</span>
      </span>
    );
  }
  return null;
}

export function PosterCard({ item }: { item: MediaItem }) {
  const { t } = useLocale();
  return (
    <Link to={itemPath(item)} className="group block min-w-0 rounded-lg">
      <div className="relative aspect-2/3 overflow-hidden rounded-lg border border-line group-hover:border-border">
        <MediaImage item={item} kinds={["poster", "thumb"]} width={360} className="size-full" />
        <Badge item={item} />
        {item.progress > 0 && (
          <div className="absolute inset-x-2 bottom-2">
            <ProgressLine value={item.progress} />
          </div>
        )}
      </div>
      <p className="mt-2 truncate text-sm font-medium">{item.title}</p>
      <p className="flex h-5 items-center gap-1.5 text-xs text-muted">
        {item.kind === "episode" ? item.seriesTitle : item.year}
        {item.favorite && <Heart aria-label={t.media.favorite} className="size-3 fill-accent text-accent" />}
      </p>
    </Link>
  );
}
