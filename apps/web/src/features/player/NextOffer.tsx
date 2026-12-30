import type { MediaItem } from "@maggi-stream/core";
import { SkipForward, X } from "lucide-react";
import { useState } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { Button, IconButton } from "../../ui/Button.tsx";
import type { PlaybackController } from "./controller.ts";
import { usePlayback } from "./usePlayer.ts";

/** Most credits are at least this long, in seconds. Lite has the same value. */
const BEFORE_END = 45;

/** Whether the film is so close to its end that somebody may want to go on. */
export function isNearEnd(position: number, duration: number): boolean {
  return duration > 0 && duration - position <= Math.min(BEFORE_END, duration / 10);
}

/** Offers the next episode during the credits. */
export function NextOffer({ controller, next, onNext, className }: {
  controller: PlaybackController;
  next: MediaItem;
  onNext(): void;
  className?: string;
}) {
  const { t } = useLocale();
  const nearEnd = usePlayback(controller, ({ phase, player }) =>
    phase === "ready" && (player.status === "playing" || player.status === "paused" || player.status === "buffering")
    && isNearEnd(player.positionSeconds, player.durationSeconds));
  const [hidden, setHidden] = useState(false);
  if (!nearEnd || hidden) return null;
  return (
    <div role="group" aria-label={t.player.nextEpisodeTitle(next.title)} className={className}>
      <Button variant="primary" onClick={onNext}><SkipForward className="fill-current" />{t.player.nextEpisode}</Button>
      <IconButton label={t.common.close} onClick={() => setHidden(true)} className="bg-bg/85"><X /></IconButton>
    </div>
  );
}
