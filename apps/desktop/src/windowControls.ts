import type { WindowControls } from "../../web/src/platform/platform.ts";
import { call } from "./ipc.ts";
import { isLinux } from "./system.ts";

type Action = "minimize" | "toggleMaximize" | "close" | "drag";

const run = (action: Action) => void call("window_action", { action }).catch(() => undefined);

/**
 * The window managers of Linux take the pointer as soon as a drag starts. The page
 * would never see the second press of a double click, so wait until the pointer moves.
 */
function dragOnceMoved(): void {
  const done = new AbortController();
  const options = { signal: done.signal };
  window.addEventListener("mouseup", () => done.abort(), options);
  window.addEventListener("mousemove", ({ movementX, movementY }) => {
    if (movementX === 0 && movementY === 0) return;
    done.abort();
    run("drag");
  }, options);
}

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
    startDrag: isLinux() ? dragOnceMoved : () => run("drag"),
  };
}
