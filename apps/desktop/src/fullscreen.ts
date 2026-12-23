import { call } from "./ipc.ts";

/**
 * WebView2 only enlarges the page inside the window. The standard API is mapped
 * to the native window here, so that the shared UI needs no special case.
 */
export function installFullscreen(): void {
  let active = false;

  const change = async (next: boolean): Promise<void> => {
    if (active === next) return;
    await call("set_fullscreen", { fullscreen: next });
    active = next;
    document.dispatchEvent(new Event("fullscreenchange"));
  };

  Object.defineProperties(document, {
    fullscreenEnabled: { configurable: true, get: () => true },
    fullscreenElement: { configurable: true, get: () => (active ? document.documentElement : null) },
    exitFullscreen: { configurable: true, value: () => change(false) },
  });
  Element.prototype.requestFullscreen = () => change(true);

  // Browsers leave full screen with Escape. Menus and dialogs handle the key first.
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !event.defaultPrevented) void change(false);
  });
}
