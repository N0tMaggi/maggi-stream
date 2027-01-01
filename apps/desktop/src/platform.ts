import { JellyfinApi, mpvDeviceProfile } from "@maggi-stream/core";
import { invoke } from "@tauri-apps/api/core";
import { AddressError, type AddressProblem, type Platform, type ServerAddress } from "../../web/src/platform/platform.ts";
import { loadCaptionModel } from "./captions.ts";
import { call } from "./ipc.ts";
import { MpvPlayer } from "./mpvPlayer.ts";
import { preload } from "./preload.ts";
import { isLinux } from "./system.ts";
import { loadTogether } from "./together.ts";
import { TauriTransport } from "./transport.ts";
import { updates } from "./updates.ts";
import { createWindowControls } from "./windowControls.ts";

/** The codes of `connect_server`, see `src-tauri/src/error.rs` and `session.rs`. */
const ADDRESS_PROBLEMS: Readonly<Record<string, AddressProblem>> = {
  "address-empty": "empty",
  "address-scheme": "scheme",
  "address-credentials": "credentials",
  "address-invalid": "invalid",
  "address-exposed": "exposed",
  "address-redirected": "redirected",
  "address-no-answer": "no-answer",
  "address-no-answer-https": "no-answer-https",
  "address-not-jellyfin": "not-jellyfin",
  "address-not-saved": "not-saved",
};

function toAddressError(error: unknown): AddressError {
  const { code, detail } = (typeof error === "object" && error !== null ? error : {}) as { code?: unknown; detail?: unknown };
  return new AddressError(ADDRESS_PROBLEMS[String(code)] ?? "unknown", typeof detail === "string" ? detail : "");
}

async function loadServerAddress(): Promise<ServerAddress> {
  let current = await call<string | null>("server_address");
  return {
    get: () => current,
    async set(address) {
      try {
        current = await invoke<string>("connect_server", { address });
      } catch (error) {
        throw toAddressError(error);
      }
    },
  };
}

export async function createDesktopPlatform(): Promise<Platform> {
  const [serverAddress, captions, together] = await Promise.all([loadServerAddress(), loadCaptionModel(), loadTogether()]);
  return {
    kind: "desktop",
    api: new JellyfinApi(new TauriTransport(), mpvDeviceProfile(isLinux() ? "ts" : "mp4")),
    serverAddress,
    windowControls: createWindowControls(),
    updates,
    captions,
    preload,
    together,
    async config() {
      return { productName: "maggi-stream", serverName: serverAddress.get() ? await call<string>("server_name") : "" };
    },
    createPlayer: (options) => new MpvPlayer(options),
  };
}
