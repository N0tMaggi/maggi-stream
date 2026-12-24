import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { CaptionModelError, type CaptionModel } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { Dialog } from "../../ui/Dialog.tsx";
import { ProgressBar } from "../../ui/ProgressBar.tsx";
import { captionModelKey } from "./modelKey.ts";

interface Props {
  model: CaptionModel;
  open: boolean;
  /** Called with true once the model is there, with false when the person does not want it. */
  onDone(installed: boolean): void;
}

/** Asks before the model is downloaded, and shows how far it is. */
export function ModelDialog({ model, open, onDone }: Props) {
  const { t, format } = useLocale();
  const client = useQueryClient();
  const [percent, setPercent] = useState(0);
  // An attempt that was cancelled has nothing to say any more.
  const attempt = useRef(0);
  const { mutate, reset, isPending, error } = useMutation({
    mutationFn: async () => {
      const mine = ++attempt.current;
      setPercent(0);
      await model.download((value) => mine === attempt.current && setPercent(value));
      return mine;
    },
    onSuccess: (mine) => {
      if (mine !== attempt.current) return;
      void client.invalidateQueries({ queryKey: captionModelKey });
      onDone(true);
    },
    networkMode: "always",
  });
  const close = () => {
    attempt.current += 1;
    if (isPending) void model.cancel().catch(() => undefined);
    reset();
    onDone(false);
  };
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => next || close()}
      title={t.captions.title}
      description={t.captions.description(format.size(model.bytes))}
    >
      {isPending && <div className="text-sm text-muted">{t.captions.downloading}<ProgressBar label={t.captions.downloading} percent={percent} /></div>}
      {error && (
        <p role="alert" className="text-sm">
          {t.captions.problems[error instanceof CaptionModelError ? error.problem : "download"]}
        </p>
      )}
      <div className="mt-4 flex justify-end gap-2">
        <Button onClick={close}>{t.common.cancel}</Button>
        {!isPending && (
          <Button variant="primary" onClick={() => mutate()}>{error ? t.common.tryAgain : t.captions.download}</Button>
        )}
      </div>
    </Dialog>
  );
}
