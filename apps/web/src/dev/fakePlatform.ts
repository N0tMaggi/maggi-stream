import type { AppUpdates, Platform } from "../platform/platform.ts";
import { createFakeApi } from "./fakeApi.ts";
import { FakePlayer } from "./fakePlayer.ts";

function createFakeUpdates(latest: string): AppUpdates {
  let dismissed = false;
  let cancelled = false;
  const found = { version: latest, canInstall: true };
  return {
    installed: "0.1.0",
    refresh: async () => (dismissed ? null : found),
    check: async () => found,
    dismiss: async () => {
      dismissed = true;
    },
    openPage: async () => undefined,
    async download(onPercent) {
      cancelled = false;
      for (let percent = 0; percent <= 100 && !cancelled; percent += 4) {
        onPercent(percent);
        await new Promise((resolve) => setTimeout(resolve, 150));
      }
    },
    cancel: async () => {
      cancelled = true;
    },
    install: async () => !location.pathname.startsWith("/play/"),
  };
}

export function createFakePlatform(): Platform {
  const newVersion = import.meta.env.VITE_FAKE_UPDATE;
  return {
    kind: "web",
    api: createFakeApi({ delayMs: 250 }),
    serverAddress: null,
    windowControls: null,
    updates: newVersion ? createFakeUpdates(newVersion) : null,
    config: async () => ({ productName: "maggi-stream", serverName: "Demo server" }),
    createPlayer: () => new FakePlayer(),
  };
}
