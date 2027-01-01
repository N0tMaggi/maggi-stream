import { useLocale } from "../../i18n/locale.ts";
import { Dialog } from "../../ui/Dialog.tsx";
import { usePlatform } from "../../platform/platform.ts";
import { SHORTCUTS } from "./shortcuts.ts";

export function ShortcutsDialog({ open, onOpenChange }: { open: boolean; onOpenChange(open: boolean): void }) {
  const { t } = useLocale();
  const { together } = usePlatform();
  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={t.player.shortcutsTitle}>
      <dl className="grid gap-2 text-sm">
        {SHORTCUTS.filter(({ action }) => action !== "together" || together).map(({ action, display }) => (
          <div key={action} className="flex items-center justify-between gap-4">
            <dt>{t.player.shortcuts[action]}</dt>
            <dd className="flex gap-1.5">
              {display.map((key) => (
                <kbd key={key} className="min-w-7 rounded-md border border-border bg-bg px-1.5 py-0.5 text-center font-mono text-xs">{key === " " ? t.player.spaceKey : key}</kbd>
              ))}
            </dd>
          </div>
        ))}
      </dl>
    </Dialog>
  );
}
