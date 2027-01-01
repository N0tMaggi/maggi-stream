import { QueryClientProvider } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import type { DataRouter } from "react-router";
import { RouterProvider } from "react-router/dom";
import { sessionKey } from "../features/auth/session.ts";
import { usePreloadSettings } from "../features/preload/usePreload.ts";
import { WindowControls } from "../features/window/WindowControls.tsx";
import { followLanguage } from "../i18n/locale.ts";
import { PlatformContext, type Platform } from "../platform/platform.ts";
import { ToastProvider } from "../ui/Toast.tsx";
import { createQueryClient } from "./queryClient.ts";
import { watchSession } from "./sessionExpiry.ts";

export function App({ platform, router }: { platform: Platform; router: DataRouter }) {
  const [{ queryClient, watched }] = useState(() => {
    const queryClient = createQueryClient();
    const api = watchSession(platform.api, () => {
      queryClient.setQueryData(sessionKey, null);
      platform.together?.leave();
    });
    const watched: Platform = {
      kind: platform.kind,
      api,
      serverAddress: platform.serverAddress,
      windowControls: platform.windowControls,
      updates: platform.updates,
      captions: platform.captions,
      preload: platform.preload,
      together: platform.together,
      config: () => platform.config(),
      createPlayer: (options) => platform.createPlayer(options),
    };
    return { queryClient, watched };
  });

  useEffect(followLanguage, []);
  usePreloadSettings(platform);

  return (
    <PlatformContext value={watched}>
      <QueryClientProvider client={queryClient}>
        <ToastProvider>
          <RouterProvider router={router} />
          <WindowControls />
        </ToastProvider>
      </QueryClientProvider>
    </PlatformContext>
  );
}
