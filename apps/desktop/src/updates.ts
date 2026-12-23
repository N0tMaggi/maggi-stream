import { Channel, invoke, type InvokeArgs } from "@tauri-apps/api/core";
import { UpdateError, type AppUpdates, type NewVersion, type UpdateProblem } from "../../web/src/platform/platform.ts";
import { version } from "../src-tauri/tauri.conf.json";
import { call } from "./ipc.ts";

/** The codes in `src-tauri/src/error.rs`. */
const PROBLEMS: Readonly<Record<string, UpdateProblem>> = {
  "update-download": "download",
  "update-damaged": "damaged",
  "update-disk": "disk",
  "update-setup": "setup",
};

async function step<T = void>(command: string, args?: InvokeArgs): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    const { code } = (typeof error === "object" && error !== null ? error : {}) as { code?: unknown };
    throw new UpdateError(PROBLEMS[String(code)] ?? "download");
  }
}

export const updates: AppUpdates = {
  installed: version,
  refresh: () => call<NewVersion | null>("check_for_update", { manual: false }).catch(() => null),
  check: () => call<NewVersion | null>("check_for_update", { manual: true }),
  dismiss: () => call("dismiss_update"),
  openPage: () => call("open_update_page"),
  download: (onPercent) => step("download_update", { percent: new Channel<number>(onPercent) }),
  cancel: () => call("cancel_update"),
  install: () => step<boolean>("install_update"),
};
