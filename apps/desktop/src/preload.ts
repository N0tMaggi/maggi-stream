import type { Preload, PreloadStatus } from "../../web/src/platform/platform.ts";
import { call } from "./ipc.ts";

export const preload: Preload = {
  configure: ({ limitBytes, episodes }) => call("configure_preload", { limitBytes, episodes }),
  status: () => call<PreloadStatus>("preload_status"),
  loadSeason: (seriesId, seasonId) => call("preload_season", { seriesId, seasonId }),
  removeSeason: (seasonId) => call("remove_preloaded_season", { seasonId }),
  clear: () => call("clear_preloaded"),
};
