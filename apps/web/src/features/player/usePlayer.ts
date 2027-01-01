import type { PlayerBackend, PlayerCapabilities } from "@maggi-stream/core";
import { useEffect, useState, useSyncExternalStore, type RefObject } from "react";
import { PlayerStartError, usePlatform, type PlayerStartProblem } from "../../platform/platform.ts";
import { settingsStore } from "../settings/store.ts";
import { PlaybackController, type PlaybackSnapshot } from "./controller.ts";

export interface ReadyPlayer {
  controller: PlaybackController;
  capabilities: PlayerCapabilities;
}

/** Creates a player inside `host` and removes it again with the component. */
export function usePlayer(host: RefObject<HTMLElement | null>): { player: ReadyPlayer | null; failed: PlayerStartProblem | null } {
  const platform = usePlatform();
  const [player, setPlayer] = useState<ReadyPlayer | null>(null);
  const [failed, setFailed] = useState<PlayerStartProblem | null>(null);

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
      controller = new PlaybackController(platform.api, backend, platform.together);
      setPlayer({ controller, capabilities });
    };
    start().catch((error: unknown) => {
      if (!cancelled) setFailed(error instanceof PlayerStartError ? error.problem : "unknown");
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

const DEFAULT_ASPECT = 16 / 9;

/** Shape of the running video. The pixel count in the library is only a first guess, since pixels need not be square. */
export function useAspect(controller: PlaybackController): number {
  const source = usePlayback(controller, (snapshot) => snapshot.source);
  const status = usePlayback(controller, ({ player }) => player.status);
  const [measured, setMeasured] = useState<number | null>(null);

  useEffect(() => {
    let cancelled = false;
    controller.backend.stats().then(
      ({ sourceWidth, sourceHeight }) => {
        if (!cancelled) setMeasured(sourceWidth > 0 && sourceHeight > 0 ? sourceWidth / sourceHeight : null);
      },
      () => undefined,
    );
    return () => {
      cancelled = true;
    };
  }, [controller, source, status]);

  const video = source?.version.video;
  return measured ?? (video && video.width > 0 && video.height > 0 ? video.width / video.height : DEFAULT_ASPECT);
}
