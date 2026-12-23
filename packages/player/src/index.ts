import type { PlayerBackend } from "@maggi-stream/core";
import { WebPlayer, type WebPlayerOptions } from "./web-player.ts";

export type { WebPlayerOptions } from "./web-player.ts";

/** Video player for browsers with live picture enhancement through WebGPU. */
export function createWebPlayer(options?: WebPlayerOptions): PlayerBackend {
  return new WebPlayer(options);
}
