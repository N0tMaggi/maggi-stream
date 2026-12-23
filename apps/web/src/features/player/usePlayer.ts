import type { PlayerBackend, PlayerCapabilities } from "@maggi-stream/core";
import { useEffect, useState, useSyncExternalStore, type RefObject } from "react";
import { usePlatform } from "../../platform/platform.ts";
import { settingsStore } from "../settings/store.ts";
import { PlaybackController, type PlaybackSnapshot } from "./controller.ts";

export interface ReadyPlayer {
  controller: PlaybackController;
  capabilities: PlayerCapabilities;
}

/** Creates a player inside `host` and removes it again with the component. */
export function usePlayer(host: RefObject<HTMLElement | null>): { player: ReadyPlayer | null; failed: boolean } {
  const platform = usePlatform();
  const [player, setPlayer] = useState<ReadyPlayer | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let cancelled = false;
    let backend: PlayerBackend | undefined;
    let controller: PlaybackController | undefined;

    const refreshCapabilities = async () => {
      const capabilities = await backend?.capabilities();
      if (cancelled || !capabilities) return;
      setPlayer((current) => current && { ...current, capabilities });
    };
    const start = async () => {
      backend = await platform.createPlayer({ onCapabilitiesChange: () => void refreshCapabilities() });
      if (cancelled || !host.current) return backend.destroy();
      await backend.mount(host.current);
      const capabilities = await backend.capabilities();
      if (cancelled) return;
      const { volume, muted } = settingsStore.get();
      backend.setVolume(volume);
      backend.setMuted(muted);
      controller = new PlaybackController(platform.api, backend);
      setPlayer({ controller, capabilities });
    };
    start().catch(() => {
      if (!cancelled) setFailed(true);
    });

    return () => {
      cancelled = true;
      controller?.destroy();
      void backend?.destroy();
      setPlayer(null);
    };
  }, [platform, host]);

  return { player, failed };
}

/** `select` must return a primitive or a stable reference. */
export function usePlayback<T>(controller: PlaybackController, select: (snapshot: PlaybackSnapshot) => T): T {
  return useSyncExternalStore(controller.subscribe, () => select(controller.getSnapshot()));
}
