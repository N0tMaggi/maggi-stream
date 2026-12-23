import { useMutation } from "@tanstack/react-query";
import { useLocale } from "../../i18n/locale.ts";
import type { AppUpdates } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { Switch } from "../../ui/Switch.tsx";
import { Row } from "../settings/Row.tsx";
import { settingsStore, useSettings } from "../settings/store.ts";
import { UpdateButtons, UpdateText } from "./UpdateActions.tsx";
import { useUpdate } from "./useUpdate.ts";

export function UpdateRows({ updates }: { updates: AppUpdates }) {
  const { t } = useLocale();
  const update = useUpdate(updates);
  const automatic = useSettings((settings) => settings.checkForUpdates);
  const { mutate: check, status, data } = useMutation({ mutationFn: () => updates.check(), networkMode: "always" });
  const found = data ?? update.announced;

  const result = {
    idle: t.updates.installedHint,
    pending: t.updates.checking,
    error: t.updates.failed,
    success: t.updates.upToDate,
  }[status];
  return (
    <>
      <Row
        title={t.updates.installed(updates.installed)}
        description={
          <span role="status" className="block">
            {found ? <><span className="block">{t.updates.available(found.version)}</span><UpdateText found={found} update={update} /></> : result}
          </span>
        }
      >
        {found ? (
          <div className="flex flex-wrap gap-2 empty:hidden"><UpdateButtons found={found} updates={updates} update={update} /></div>
        ) : (
          <Button disabled={status === "pending"} onClick={() => check()}>{t.updates.checkNow}</Button>
        )}
      </Row>
      <Row title={t.updates.automatic} description={t.updates.automaticHint}>
        <Switch
          label={t.updates.automatic}
          checked={automatic}
          onChange={(checkForUpdates) => settingsStore.update(() => ({ checkForUpdates }))}
        />
      </Row>
    </>
  );
}
