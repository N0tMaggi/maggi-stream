import type { Platform } from "../platform/platform.ts";
import { createFakeApi } from "./fakeApi.ts";
import { FakePlayer } from "./fakePlayer.ts";

export function createFakePlatform(): Platform {
  return {
    kind: "web",
    api: createFakeApi({ delayMs: 250 }),
    serverAddress: null,
    windowControls: null,
    config: async () => ({ productName: "maggi-stream", serverName: "Demo server" }),
    createPlayer: () => new FakePlayer(),
  };
}
