import { JellyfinApi, mpvDeviceProfile } from "@maggi-stream/core";
import type { Platform, ServerAddress } from "../../web/src/platform/platform.ts";
import { call } from "./ipc.ts";
import { MpvPlayer } from "./mpvPlayer.ts";
import { TauriTransport } from "./transport.ts";
import { createWindowControls } from "./windowControls.ts";

async function loadServerAddress(): Promise<ServerAddress> {
  let current = await call<string | null>("server_address");
  return {
    get: () => current,
    async set(address) {
      current = await call<string>("connect_server", { address });
    },
  };
}

export async function createDesktopPlatform(): Promise<Platform> {
  const serverAddress = await loadServerAddress();
  return {
    kind: "desktop",
    api: new JellyfinApi(new TauriTransport(), mpvDeviceProfile()),
    serverAddress,
    windowControls: createWindowControls(),
    async config() {
      return { productName: "maggi-stream", serverName: serverAddress.get() ? await call<string>("server_name") : "" };
    },
    createPlayer: (options) => new MpvPlayer(options),
  };
}
