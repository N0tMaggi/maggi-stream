import { useLocation } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { usePlatform, type AppUpdates } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { UpdateButtons, UpdateText } from "./UpdateActions.tsx";
import { useUpdate } from "./useUpdate.ts";

/** Part of the shell, so it never appears over the player or the sign-in screen. */
export function UpdateNotice() {
  const { updates } = usePlatform();
  return updates && <Notice updates={updates} />;
}

function Notice({ updates }: { updates: AppUpdates }) {
  const { t } = useLocale();
  const { pathname } = useLocation();
  const update = useUpdate(updates);
  // The settings show the same themselves.
  const found = pathname === "/settings" ? null : update.announced;
  const canWait = update.step.name !== "downloading" && update.step.name !== "installing";
  return (
    <div role="status" className="fixed right-4 bottom-4 z-20 max-w-[calc(100vw-2rem)]">
      {found && (
        <div className="w-88 max-w-full rounded-xl border border-border bg-surface p-4">
          <p className="text-sm font-medium">{t.updates.available(found.version)}</p>
          <div className="mt-0.5 text-sm text-muted"><UpdateText found={found} update={update} /></div>
          <div className="mt-3 flex flex-wrap gap-2 empty:hidden">
            <UpdateButtons found={found} updates={updates} update={update} />
            {canWait && <Button variant="ghost" onClick={update.dismiss}>{t.updates.later}</Button>}
          </div>
        </div>
      )}
    </div>
  );
}
