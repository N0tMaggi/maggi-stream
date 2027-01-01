import { Menu } from "lucide-react";
import { Dialog } from "radix-ui";
import { useState } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { IconButton } from "../../ui/Button.tsx";
import { Sidebar } from "./Sidebar.tsx";

export function MobileNav({ onTogether }: { onTogether(): void }) {
  const { t } = useLocale();
  const [open, setOpen] = useState(false);
  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Trigger asChild>
        <IconButton label={t.shell.openMenu} className="md:hidden">
          <Menu />
        </IconButton>
      </Dialog.Trigger>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-bg/80" />
        <Dialog.Content aria-describedby={undefined} className="fixed inset-y-0 left-0 z-50 w-72 border-r border-line bg-surface">
          <Dialog.Title className="sr-only">{t.shell.menu}</Dialog.Title>
          <Sidebar
            onNavigate={() => setOpen(false)}
            onTogether={() => {
              setOpen(false);
              onTogether();
            }}
          />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
