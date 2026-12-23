import { useLocale } from "../../i18n/locale.ts";
import type { AppUpdates, NewVersion } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { useToast } from "../../ui/Toast.tsx";
import type { useUpdate } from "./useUpdate.ts";

interface Props {
  found: NewVersion;
  updates: AppUpdates;
  update: ReturnType<typeof useUpdate>;
}

/** What is going on with the found version, in one line. */
export function UpdateText({ found, update: { step } }: Omit<Props, "updates">) {
  const { t, format } = useLocale();
  switch (step.name) {
    case "idle":
      return found.canInstall ? t.updates.installHint : t.updates.availableHint;
    case "downloading":
      return (
        <>
          {t.updates.downloading}
          {/* Read out as a progress bar, not as a new message for every percent. */}
          <span
            role="progressbar"
            aria-label={t.updates.downloading}
            aria-valuenow={step.percent}
            aria-valuemin={0}
            aria-valuemax={100}
            className="mt-2 flex items-center gap-3"
          >
            <span className="h-1 flex-1 overflow-hidden rounded-full bg-border">
              <span className="block h-full bg-accent" style={{ width: `${step.percent}%` }} />
            </span>
            <span aria-hidden className="w-11 text-right tabular-nums">{format.percent(step.percent / 100)}</span>
          </span>
        </>
      );
    case "ready":
      return t.updates.ready;
    case "installing":
      return t.updates.installing;
    case "failed":
      return t.updates.problems[step.problem];
  }
}

export function UpdateButtons({ found, updates, update: { step, start, install, cancel } }: Props) {
  const { t } = useLocale();
  const toast = useToast();
  const page = (
    <Button onClick={() => void updates.openPage().catch(() => toast(t.updates.notOpened))}>{t.updates.download}</Button>
  );
  if (!found.canInstall) return page;
  switch (step.name) {
    case "idle":
      return <Button onClick={() => start(found)}>{t.updates.install}</Button>;
    case "downloading":
      return <Button onClick={cancel}>{t.common.cancel}</Button>;
    case "ready":
      return <Button onClick={install}>{t.updates.installReady}</Button>;
    case "installing":
      return null;
    case "failed":
      return <>{page}<Button onClick={() => start(found)}>{t.common.tryAgain}</Button></>;
  }
}
