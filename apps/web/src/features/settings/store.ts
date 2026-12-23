import { useSyncExternalStore } from "react";
import { parseSettings, type AppSettings, type PlaybackDefaults } from "./schema.ts";

export const STORAGE_KEY = "maggi-stream.settings";

export interface SettingsStore {
  get(): AppSettings;
  update(change: (settings: AppSettings) => Partial<AppSettings>): void;
  subscribe(listener: () => void): () => void;
}

export function createSettingsStore(storage: Storage): SettingsStore {
  const listeners = new Set<() => void>();
  const notify = () => listeners.forEach((listener) => listener());

  const read = (): AppSettings => {
    try {
      return parseSettings(JSON.parse(storage.getItem(STORAGE_KEY) ?? "null"));
    } catch {
      return parseSettings(null);
    }
  };
  let current = read();

  // Another tab has changed the settings.
  window.addEventListener("storage", (event) => {
    if (event.storageArea !== storage || (event.key !== STORAGE_KEY && event.key !== null)) return;
    current = read();
    notify();
  });

  return {
    get: () => current,
    update(change) {
      current = { ...current, ...change(current) };
      try {
        storage.setItem(STORAGE_KEY, JSON.stringify(current));
      } catch {
        // Storage is full or blocked. The settings still apply until the page is closed.
      }
      notify();
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

export const settingsStore = createSettingsStore(localStorage);

/** `select` must return a stable value, such as a field of the settings. */
export function useSettings<T>(select: (settings: AppSettings) => T): T {
  return useSyncExternalStore(settingsStore.subscribe, () => select(settingsStore.get()));
}

export function updatePlaybackDefaults(change: Partial<PlaybackDefaults>): void {
  settingsStore.update(({ playback }) => ({ playback: { ...playback, ...change } }));
}
