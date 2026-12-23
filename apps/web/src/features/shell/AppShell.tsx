import { PanelLeft } from "lucide-react";
import { Suspense } from "react";
import { Outlet } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { settingsStore, useSettings } from "../settings/store.ts";
import { IconButton } from "../../ui/Button.tsx";
import { WindowControlsSpace } from "../window/WindowControls.tsx";
import { MobileNav } from "./MobileNav.tsx";
import { PageScroll } from "./PageScroll.tsx";
import { SearchBox } from "./SearchBox.tsx";
import { Sidebar } from "./Sidebar.tsx";
import { UpdateNotice } from "../updates/UpdateNotice.tsx";

export function AppShell() {
  const { t } = useLocale();
  const collapsed = useSettings((settings) => settings.sidebarCollapsed);
  const toggleSidebar = () => settingsStore.update((settings) => ({ sidebarCollapsed: !settings.sidebarCollapsed }));

  return (
    <div className="flex min-h-dvh">
      <a href="#content" className="fixed top-2 left-2 z-50 -translate-y-20 rounded-lg bg-accent px-4 py-2 text-sm font-medium text-on-accent focus:translate-y-0">
        {t.shell.skipToContent}
      </a>
      <aside className={`sticky top-0 h-dvh shrink-0 border-r border-line bg-surface max-md:hidden ${collapsed ? "w-[60px]" : "w-64"}`}>
        <Sidebar collapsed={collapsed} />
      </aside>
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="sticky top-0 z-20 flex h-14 items-center gap-3 border-b border-line bg-bg px-4 md:px-5">
          <MobileNav />
          <IconButton
            label={collapsed ? t.shell.expandSidebar : t.shell.collapseSidebar}
            aria-expanded={!collapsed}
            onClick={toggleSidebar}
            className="max-md:hidden"
          >
            <PanelLeft />
          </IconButton>
          <SearchBox />
          <WindowControlsSpace className="-mr-4 ml-auto md:-mr-5" />
        </header>
        <PageScroll>
          <main id="content" tabIndex={-1} className="mx-auto w-full max-w-[1600px] flex-1 px-4 py-6 outline-none md:px-12 md:py-8">
            <Suspense>
              <Outlet />
            </Suspense>
          </main>
        </PageScroll>
      </div>
      <UpdateNotice />
    </div>
  );
}
