import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { useLocale } from "../../i18n/locale.ts";
import type { Platform, Preload, PreloadStatus } from "../../platform/platform.ts";
import { useToast } from "../../ui/Toast.tsx";
import { useSettings } from "../settings/store.ts";

const statusKey = ["preload"] as const;
/** Asks only the app itself, so this costs next to nothing. */
const REFRESH_MS = 2000;
const NOTHING: PreloadStatus = { bytes: 0, films: [], seasons: [], problem: null };

/** Tells the app what the settings say. */
export function usePreloadSettings({ preload }: Platform): void {
  const { preloadEpisodes, preloadGigabytes, maxBitrate } = useSettings((settings) => settings.playback);
  // Only the original can be loaded early. With a limit, the server converts while the film plays.
  const episodes = maxBitrate === null ? preloadEpisodes : 0;
  useEffect(() => {
    preload?.configure({ episodes, limitBytes: preloadGigabytes * 1024 ** 3 }).catch(() => undefined);
  }, [preload, episodes, preloadGigabytes]);
}

export function usePreloadStatus(preload: Preload | null): PreloadStatus {
  const { data = NOTHING } = useQuery({
    queryKey: statusKey,
    queryFn: () => preload?.status() ?? NOTHING,
    enabled: preload !== null,
    networkMode: "always",
    staleTime: 0,
    refetchInterval: REFRESH_MS,
  });
  return data;
}

/** Runs something that changes the status and shows the result at once. */
export function usePreloadAction() {
  const { t } = useLocale();
  const toast = useToast();
  const client = useQueryClient();
  return useMutation({
    mutationFn: (action: () => Promise<void>) => action(),
    onError: () => toast(t.preload.failed),
    onSettled: () => client.invalidateQueries({ queryKey: statusKey }),
    networkMode: "always",
  });
}
