import type { MediaApi, PlayerBackend } from "@maggi-stream/core";
import { createContext, use } from "react";

export interface AppConfig {
  productName: string;
  serverName: string;
}

/** Only for platforms where the person picks the Jellyfin server. */
export interface ServerAddress {
  get(): string | null;
  /** Checks and stores the address. Rejects with a readable message. */
  set(address: string): Promise<void>;
}

export interface PlayerOptions {
  /** To be called when `capabilities()` would answer differently, for example after loading an HDR file. */
  onCapabilitiesChange(): void;
}

/** Everything that differs between the website and the desktop app. */
export interface Platform {
  readonly kind: "web" | "desktop";
  readonly api: MediaApi;
  /** `null` when the operator has fixed the server, as on the website. */
  readonly serverAddress: ServerAddress | null;
  config(): Promise<AppConfig>;
  /** A new surface per call. May be async so that the player code loads on demand. */
  createPlayer(options: PlayerOptions): PlayerBackend | Promise<PlayerBackend>;
}

export const PlatformContext = createContext<Platform | null>(null);

export function usePlatform(): Platform {
  const platform = use(PlatformContext);
  if (!platform) throw new Error("PlatformContext is missing");
  return platform;
}

export function useApi(): MediaApi {
  return usePlatform().api;
}
