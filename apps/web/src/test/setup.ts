import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";
import { DEFAULT_SETTINGS } from "../features/settings/schema.ts";
import { settingsStore } from "../features/settings/store.ts";

// jsdom has no layout and no canvas.
vi.stubGlobal("ResizeObserver", class {
  observe() {}
  unobserve() {}
  disconnect() {}
});
vi.stubGlobal("scrollTo", () => undefined);
HTMLCanvasElement.prototype.getContext = () => null;
Element.prototype.scrollIntoView = () => undefined;
Element.prototype.hasPointerCapture = () => false;
Element.prototype.releasePointerCapture = () => undefined;

afterEach(() => {
  cleanup();
  sessionStorage.clear();
  settingsStore.update(() => DEFAULT_SETTINGS);
});
