import type { WindowControls } from "../../web/src/platform/platform.ts";
import { call } from "./ipc.ts";

type Action = "minimize" | "toggleMaximize" | "close" | "drag";

const run = (action: Action) => void call("window_action", { action }).catch(() => undefined);

/** Replaces the native title bar. */
export function createWindowControls(): WindowControls {
  const listeners = new Set<() => void>();
  let maximized = false;

  const refresh = async () => {
    const now = await call<boolean>("window_maximized").catch(() => maximized);
    if (now === maximized) return;
    maximized = now;
    listeners.forEach((listener) => listener());
  };
  // Also covers snapping and shortcuts such as Win+Up.
  window.addEventListener("resize", () => void refresh());
  void refresh();

  return {
    isMaximized: () => maximized,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    minimize: () => run("minimize"),
    toggleMaximize: () => run("toggleMaximize"),
    close: () => run("close"),
    startDrag: () => run("drag"),
  };
}
