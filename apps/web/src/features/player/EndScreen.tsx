import type { MediaItem } from "@maggi-stream/core";
import { Play, RotateCcw } from "lucide-react";
import { useEffect, useState } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { episodeCode } from "../../lib/format.ts";
import { Button } from "../../ui/Button.tsx";
import { MediaImage } from "../media/MediaImage.tsx";
import { useSettings } from "../settings/store.ts";

const COUNTDOWN_SECONDS = 8;

interface Props {
  hasNext: boolean;
  /** `null` also when something follows, but nobody knows what. */
  next: MediaItem | null;
  /** Starts the next episode after a few seconds if the settings say so. */
  countdown: boolean;
  onNext(): void;
  onReplay(): void;
  onLeave(): void;
}

export function EndScreen({ hasNext, next, countdown, onNext, onReplay, onLeave }: Props) {
  const { t } = useLocale();
  const autoplay = useSettings((settings) => settings.playback.autoplayNext);
  const [cancelled, setCancelled] = useState(false);
  const counting = hasNext && countdown && autoplay && !cancelled;

  return (
    <div className="absolute inset-0 z-20 grid place-items-center bg-bg/90 p-6">
      <div className="grid w-full max-w-sm gap-4">
        {next && (
          <>
            <MediaImage item={next} kinds={["thumb", "backdrop"]} width={480} className="aspect-video w-full rounded-lg border border-border" />
            <div>
              <h2 className="text-lg font-semibold tracking-tight">{next.title}</h2>
              <p className="text-sm text-muted">{`${next.seriesTitle ?? ""} ${episodeCode(next, t)}`}</p>
            </div>
          </>
        )}
        <div className="flex flex-wrap justify-center gap-2">
          {hasNext && (
            <Button variant="primary" onClick={onNext} autoFocus>
              <Play className="fill-current" />
              {counting ? <Countdown onDone={onNext} /> : t.player.nextEpisode}
            </Button>
          )}
          {counting && <Button onClick={() => setCancelled(true)}>{t.common.cancel}</Button>}
          {!counting && <Button onClick={onReplay}><RotateCcw />{t.player.watchAgain}</Button>}
          {!counting && <Button onClick={onLeave}>{t.player.closePlayer}</Button>}
        </div>
      </div>
    </div>
  );
}

function Countdown({ onDone }: { onDone(): void }) {
  const { t } = useLocale();
  const [seconds, setSeconds] = useState(COUNTDOWN_SECONDS);
  useEffect(() => {
    if (seconds === 0) {
      onDone();
      return;
    }
    const timer = setTimeout(() => setSeconds(seconds - 1), 1000);
    return () => clearTimeout(timer);
    // `onDone` changes with every render of the player and must not restart the second.
  }, [seconds]);
  return <span className="tabular-nums">{t.player.nextEpisodeIn(seconds)}</span>;
}
