import { ApiError, browserDeviceProfile, browserMediaProbe, HttpTransport, JellyfinApi } from "@maggi-stream/core";
import type { AppConfig, Platform } from "./platform.ts";

async function loadConfig(): Promise<AppConfig> {
  const response = await fetch("/api/config").catch(() => null);
  if (!response?.ok) throw new ApiError("unreachable", "The server does not respond.");
  return (await response.json()) as AppConfig;
}

export function createWebPlatform(): Platform {
  return {
    kind: "web",
    api: new JellyfinApi(new HttpTransport(), browserDeviceProfile(browserMediaProbe())),
    serverAddress: null,
    windowControls: null,
    updates: null,
    captions: null,
    preload: null,
    together: null,
    config: loadConfig,
    async createPlayer(options) {
      const { createWebPlayer } = await import("@maggi-stream/player");
      return createWebPlayer(options);
    },
  };
}
