import type { AppUpdates } from "../../web/src/platform/platform.ts";
import { version } from "../src-tauri/tauri.conf.json";
import { call } from "./ipc.ts";

export const updates: AppUpdates = {
  installed: version,
  refresh: () => call<string | null>("check_for_update", { manual: false }).catch(() => null),
  check: () => call<string | null>("check_for_update", { manual: true }),
  dismiss: () => call("dismiss_update"),
  openPage: () => call("open_update_page"),
};
