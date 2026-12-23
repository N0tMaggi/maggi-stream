import type { ImageKind, MediaItem } from "@maggi-stream/core";
import { clsx } from "clsx";
import { Film, Tv } from "lucide-react";
import { useState } from "react";
import { useApi } from "../../platform/platform.ts";

interface Props {
  item: MediaItem;
  /** First available kind wins. */
  kinds: readonly ImageKind[];
  width: number;
  className?: string;
  eager?: boolean;
}

/** Decorative: the title is always shown as text next to it. */
export function MediaImage({ item, kinds, width, className, eager = false }: Props) {
  const api = useApi();
  const url = kinds.reduce<string | null>((found, kind) => found ?? api.imageUrl(item, kind, width), null);
  const [failedUrl, setFailedUrl] = useState<string | null>(null);

  if (!url || url === failedUrl) {
    const Icon = item.kind === "movie" ? Film : Tv;
    return (
      <div className={clsx("grid place-items-center bg-raised text-muted", className)}>
        <Icon aria-hidden className="size-8" strokeWidth={1.25} />
      </div>
    );
  }
  return (
    <img
      src={url}
      alt=""
      loading={eager ? "eager" : "lazy"}
      decoding="async"
      onError={() => setFailedUrl(url)}
      className={clsx("bg-raised object-cover", className)}
    />
  );
}
