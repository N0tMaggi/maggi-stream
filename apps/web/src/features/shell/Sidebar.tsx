import type { Library } from "@maggi-stream/core";
import { clsx } from "clsx";
import { Clapperboard, Heart, House, Library as LibraryIcon, LogOut, Settings, Tv, UserRound, type LucideIcon } from "lucide-react";
import { useState } from "react";
import { NavLink } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { useApi } from "../../platform/platform.ts";
import { IconButton } from "../../ui/Button.tsx";
import { useConfig, useSignOut, useUser } from "../auth/session.ts";
import { useLibraries } from "../media/queries.ts";

const LIBRARY_ICONS: Record<Library["kind"], LucideIcon> = { movies: Clapperboard, series: Tv, mixed: LibraryIcon };

interface Props {
  collapsed?: boolean;
  /** Lets the mobile drawer close itself. */
  onNavigate?(): void;
}

export function Sidebar({ collapsed = false, onNavigate }: Props) {
  const { t } = useLocale();
  const libraries = useLibraries();
  const config = useConfig();

  const item = (to: string, label: string, Icon: LucideIcon) => (
    <li key={to}>
      <NavLink
        to={to}
        end={to === "/"}
        onClick={onNavigate}
        title={collapsed ? label : undefined}
        className={({ isActive }) =>
          clsx(
            "relative flex h-9 items-center gap-3 rounded-lg px-3 text-sm transition-colors",
            isActive
              ? "bg-raised font-medium before:absolute before:inset-y-2 before:left-0 before:w-[3px] before:rounded-full before:bg-accent"
              : "text-text hover:bg-raised",
          )
        }
      >
        <Icon aria-hidden className="size-4 shrink-0" />
        <span className={collapsed ? "sr-only" : "truncate"}>{label}</span>
      </NavLink>
    </li>
  );

  return (
    <div className="flex h-full flex-col">
      <div className="flex h-16 shrink-0 items-center gap-2.5 px-3.5">
        <img src="/brand/maggi-logo-outline.webp" alt="" width={32} height={32} className="size-8" />
        <div className={collapsed ? "sr-only" : "min-w-0"}>
          <p className="truncate text-sm font-semibold">{config.data?.productName ?? "maggi-stream"}</p>
          <p className="truncate text-xs text-muted">{config.data?.serverName}</p>
        </div>
      </div>
      <nav aria-label={t.shell.navigation} className="flex-1 overflow-y-auto px-2 py-2">
        <ul className="grid gap-0.5">
          {item("/", t.shell.home, House)}
          {libraries.data?.map(({ id, name, kind }) => item(`/library/${encodeURIComponent(id)}`, name, LIBRARY_ICONS[kind]))}
          {item("/favorites", t.shell.favorites, Heart)}
          {item("/settings", t.shell.settings, Settings)}
        </ul>
      </nav>
      <Account collapsed={collapsed} />
    </div>
  );
}

function Account({ collapsed }: { collapsed: boolean }) {
  const { t } = useLocale();
  const user = useUser();
  const signOut = useSignOut();
  return (
    <div className={clsx("flex shrink-0 items-center gap-2.5 border-t border-line p-3", collapsed && "flex-col")}>
      <Avatar />
      <span className={collapsed ? "sr-only" : "min-w-0 flex-1 truncate text-sm"}>{user.name}</span>
      <IconButton label={t.signIn.signOut} onClick={() => signOut.mutate()} disabled={signOut.isPending}>
        <LogOut />
      </IconButton>
    </div>
  );
}

function Avatar() {
  const url = useApi().avatarUrl(useUser());
  const [failed, setFailed] = useState(false);
  if (!url || failed) return <UserRound aria-hidden className="ml-1 size-4 shrink-0" />;
  return <img src={url} alt="" onError={() => setFailed(true)} className="size-7 shrink-0 rounded-full object-cover" />;
}
