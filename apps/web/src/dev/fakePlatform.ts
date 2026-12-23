import type { AppUpdates, Platform } from "../platform/platform.ts";
import { createFakeApi } from "./fakeApi.ts";
import { FakePlayer } from "./fakePlayer.ts";

function createFakeUpdates(latest: string): AppUpdates {
  let dismissed = false;
  return {
    installed: "0.1.0",
    refresh: async () => (dismissed ? null : latest),
    check: async () => latest,
    dismiss: async () => {
      dismissed = true;
    },
    openPage: async () => undefined,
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
