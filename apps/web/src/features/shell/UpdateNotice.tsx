import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useLocale } from "../../i18n/locale.ts";
import { usePlatform, type AppUpdates } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { useToast } from "../../ui/Toast.tsx";
import { settingsStore, useSettings } from "../settings/store.ts";

/** Leaves the start of the app to the things people are waiting for. */
export const CHECK_DELAY_MS = 5000;

const updateKey = ["update"];

async function checkAfterStart(updates: AppUpdates): Promise<string | null> {
  await new Promise((resolve) => setTimeout(resolve, CHECK_DELAY_MS));
  return settingsStore.get().checkForUpdates ? updates.refresh() : null;
}

/** Part of the shell, so it never appears over the player or the sign-in screen. */
export function UpdateNotice() {
  const { updates } = usePlatform();
  const automatic = useSettings((settings) => settings.checkForUpdates);
  return updates && automatic ? <Notice updates={updates} /> : null;
}

function Notice({ updates }: { updates: AppUpdates }) {
  const { t } = useLocale();
  const toast = useToast();
  const queryClient = useQueryClient();
  // Once per start: the answer is kept while the player replaces the shell.
  const { data: version } = useQuery({
    queryKey: updateKey,
    queryFn: () => checkAfterStart(updates),
    staleTime: Infinity,
    gcTime: Infinity,
    networkMode: "always",
  });

  const dismiss = () => {
    queryClient.setQueryData(updateKey, null);
    void updates.dismiss().catch(() => undefined);
  };
  return (
    <div role="status" className="fixed right-4 bottom-4 z-20 max-w-[calc(100vw-2rem)]">
      {version && (
        <div className="w-80 max-w-full rounded-xl border border-border bg-surface p-4">
          <p className="text-sm font-medium">{t.updates.available(version)}</p>
          <p className="mt-0.5 text-sm text-muted">{t.updates.availableHint}</p>
          <div className="mt-3 flex flex-wrap gap-2">
            <Button onClick={() => void updates.openPage().catch(() => toast(t.updates.notOpened))}>{t.updates.download}</Button>
            <Button variant="ghost" onClick={dismiss}>{t.updates.later}</Button>
          </div>
        </div>
      )}
    </div>
  );
}
