import type { RouteObject } from "react-router";
import { RequireSession } from "../features/auth/RequireSession.tsx";
import { SignInPage } from "../features/auth/SignInPage.tsx";
import { AppShell } from "../features/shell/AppShell.tsx";
import { PlayerLayer } from "../features/player/PlayerLayer.tsx";
import { HomePage } from "../features/home/HomePage.tsx";
import { NotFoundPage, RouteErrorPage } from "../features/shell/ErrorPages.tsx";

export const routes: RouteObject[] = [
  {
    errorElement: <RouteErrorPage />,
    // Pages that load on demand start empty, their skeletons follow right after.
    hydrateFallbackElement: <></>,
    children: [
      { path: "/sign-in", element: <SignInPage /> },
      {
        element: <RequireSession><PlayerLayer /></RequireSession>,
        children: [
          {
            element: <AppShell />,
            children: [
              { index: true, element: <HomePage /> },
              { path: "library/:id", lazy: () => import("../features/library/LibraryPage.tsx") },
              { path: "favorites", lazy: () => import("../features/library/FavoritesPage.tsx") },
              { path: "search", lazy: () => import("../features/library/SearchPage.tsx") },
              { path: "item/:id", lazy: () => import("../features/detail/DetailPage.tsx") },
              { path: "settings", lazy: () => import("../features/settings/SettingsPage.tsx") },
              { path: "*", element: <NotFoundPage /> },
            ],
          },
          // `PlayerLayer` shows the film. The address only waits for its code.
          { path: "play/:id", lazy: () => import("../features/player/PlayerPage.tsx").then(() => ({ element: null })) },
        ],
      },
    ],
  },
];
