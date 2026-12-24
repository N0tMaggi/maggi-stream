import { useLocale } from "../i18n/locale.ts";

/** Read out as a progress bar, not as a new message for every percent. */
export function ProgressBar({ label, percent }: { label: string; percent: number }) {
  const { format } = useLocale();
  return (
    <span
      role="progressbar"
      aria-label={label}
      aria-valuenow={percent}
      aria-valuemin={0}
      aria-valuemax={100}
      className="mt-2 flex items-center gap-3"
    >
      <span className="h-1 flex-1 overflow-hidden rounded-full bg-border">
        <span className="block h-full bg-accent" style={{ width: `${percent}%` }} />
      </span>
      <span aria-hidden className="w-11 text-right tabular-nums">{format.percent(percent / 100)}</span>
    </span>
  );
}
