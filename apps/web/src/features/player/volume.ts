import type { PlayerBackend } from "@maggi-stream/core";
import { settingsStore } from "../settings/store.ts";

/** Volume changes are kept for the next title. */
export function changeVolume(backend: PlayerBackend, value: number): void {
  const volume = Math.min(1, Math.max(0, Math.round(value * 100) / 100));
  backend.setVolume(volume);
  backend.setMuted(false);
  settingsStore.update(() => ({ volume, muted: false }));
}

export function toggleMute(backend: PlayerBackend): void {
  const muted = !backend.getState().muted;
  backend.setMuted(muted);
  settingsStore.update(() => ({ muted }));
}
