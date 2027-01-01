import { useEffect, useState } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { Button } from "../../ui/Button.tsx";

/** A connection that is back at once is not worth a message. */
const LOST_MS = 800;

interface Props {
  connected: boolean;
  /** Somebody else is still loading. */
  waiting: boolean;
  /** Starts without those who are still loading. */
  onStart(): void;
  /** Without a connection the group cannot be asked for anything, so this frees the film. */
  onLeave(): void;
}

/** Says above the film why it does not go on. Also lies above the screen after the end. */
export function GroupOverlay({ connected, waiting, onStart, onLeave }: Props) {
  const { t } = useLocale();
  return (
    <div role="status" className="pointer-events-none absolute inset-x-4 top-20 z-20 flex justify-center">
      {!connected && <Lost onLeave={onLeave} />}
      {connected && waiting && <Message text={t.together.states.waiting} action={t.together.startAnyway} onAction={onStart} />}
    </div>
  );
}

function Lost({ onLeave }: { onLeave(): void }) {
  const { t } = useLocale();
  const [shown, setShown] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setShown(true), LOST_MS);
    return () => clearTimeout(timer);
  }, []);
  return shown && <Message text={t.together.notConnected} action={t.together.leave} onAction={onLeave} />;
}

function Message({ text, action, onAction }: { text: string; action: string; onAction(): void }) {
  return (
    <div className="pointer-events-auto flex max-w-lg flex-wrap items-center justify-center gap-x-4 gap-y-2 rounded-xl border border-border bg-surface px-4 py-3 text-sm">
      <p>{text}</p>
      <Button onClick={onAction}>{action}</Button>
    </div>
  );
}
