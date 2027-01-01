import { useState, type CSSProperties, type PointerEvent } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { formatTime } from "../../lib/format.ts";
import type { PlaybackController } from "./controller.ts";
import { usePlayback } from "./usePlayer.ts";

const KEY_STEP_SECONDS = 5;

export function SeekBar({ controller }: { controller: PlaybackController }) {
  const { t } = useLocale();
  const position = usePlayback(controller, ({ player }) => player.positionSeconds);
  const duration = usePlayback(controller, ({ player }) => player.durationSeconds);
  const buffered = usePlayback(controller, ({ player }) => player.bufferedSeconds);
  const seekingTo = usePlayback(controller, (snapshot) => snapshot.seekingTo);
  const [scrub, setScrub] = useState<number | null>(null);
  const [hover, setHover] = useState<number | null>(null);

  const shown = scrub ?? seekingTo ?? position;
  const percent = (seconds: number) => (duration > 0 ? `${Math.min(100, (seconds / duration) * 100)}%` : "0%");

  const showTime = (event: PointerEvent<HTMLElement>) => {
    const { left, width } = event.currentTarget.getBoundingClientRect();
    setHover(Math.min(1, Math.max(0, (event.clientX - left) / width)) * duration);
  };
  const finishScrub = () => {
    if (scrub !== null) controller.seek(scrub);
    setScrub(null);
  };
  const tooltip = scrub ?? hover;

  return (
    <div className="relative h-5" onPointerMove={showTime} onPointerLeave={() => setHover(null)}>
      <div aria-hidden className="absolute inset-x-0 top-2 h-1 overflow-hidden rounded-full bg-border">
        <div className="absolute inset-y-0 left-0 bg-muted" style={{ width: percent(buffered) }} />
        <div className="absolute inset-y-0 left-0 bg-accent" style={{ width: percent(shown) }} />
      </div>
      {tooltip !== null && duration > 0 && (
        <span
          aria-hidden
          className="pointer-events-none absolute bottom-full mb-1 -translate-x-1/2 rounded-md border border-border bg-surface px-2 py-1 text-xs tabular-nums"
          style={{ left: `clamp(24px, ${percent(tooltip)}, calc(100% - 24px))` }}
        >
          {formatTime(tooltip)}
        </span>
      )}
      <input
        type="range"
        aria-label={t.player.position}
        aria-valuetext={t.common.of(formatTime(shown), formatTime(duration))}
        min={0}
        max={duration || 1}
        step={0.1}
        value={Math.min(shown, duration || 1)}
        disabled={duration <= 0}
        onPointerDown={() => setScrub(position)}
        onChange={(event) => setScrub(event.target.valueAsNumber)}
        onPointerUp={finishScrub}
        onPointerCancel={() => setScrub(null)}
        onKeyDown={(event) => {
          const direction = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key];
          if (direction === undefined) return;
          event.preventDefault();
          controller.skip(direction * KEY_STEP_SECONDS);
        }}
        className="slider absolute inset-0 w-full"
        style={{ "--slider-color": "transparent", "--slider-track": "transparent" } as CSSProperties}
      />
    </div>
  );
}
