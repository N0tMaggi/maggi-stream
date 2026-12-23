import { useMutation } from "@tanstack/react-query";
import { useLocale } from "../../i18n/locale.ts";
import type { AppUpdates } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { Switch } from "../../ui/Switch.tsx";
import { useToast } from "../../ui/Toast.tsx";
import { Row } from "./Row.tsx";
import { settingsStore, useSettings } from "./store.ts";

export function UpdateRows({ updates }: { updates: AppUpdates }) {
  const { t } = useLocale();
  const toast = useToast();
  const automatic = useSettings((settings) => settings.checkForUpdates);
  const { mutate: check, status, data: found } = useMutation({ mutationFn: () => updates.check(), networkMode: "always" });

  const result = {
    idle: t.updates.installedHint,
    pending: t.updates.checking,
    error: t.updates.failed,
    success: found ? t.updates.available(found) : t.updates.upToDate,
  }[status];
  return (
    <>
      <Row title={t.updates.installed(updates.installed)} description={<span role="status">{result}</span>}>
        {found ? (
          <Button onClick={() => void updates.openPage().catch(() => toast(t.updates.notOpened))}>{t.updates.download}</Button>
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
