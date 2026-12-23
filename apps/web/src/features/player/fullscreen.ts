import { useSyncExternalStore } from "react";

const subscribe = (listener: () => void) => {
  document.addEventListener("fullscreenchange", listener);
  return () => document.removeEventListener("fullscreenchange", listener);
};

export const fullscreenAvailable = () => document.fullscreenEnabled === true;

/** The whole page goes full screen, so that menus and dialogs stay visible above the video. */
export function toggleFullscreen(): void {
  if (!fullscreenAvailable()) return;
  const change = document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen();
  change.catch(() => undefined);
}

export function leaveFullscreen(): void {
  if (document.fullscreenElement) document.exitFullscreen().catch(() => undefined);
}

export const useFullscreen = () => useSyncExternalStore(subscribe, () => Boolean(document.fullscreenElement));
