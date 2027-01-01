import { Channel, invoke, type InvokeArgs } from "@tauri-apps/api/core";
import {
  TogetherError, type Together, type TogetherEvent, type TogetherGroup, type TogetherProblem, type TogetherStatus,
} from "../../web/src/platform/platform.ts";

/** The codes in `src-tauri/src/error.rs`. */
const PROBLEMS: Readonly<Record<string, TogetherProblem>> = {
  "together-not-allowed": "not-allowed",
  "together-group-gone": "group-gone",
  "together-no-library-access": "no-library-access",
  "together-connection": "connection",
};

const OUTSIDE: TogetherStatus = {
  group: null, state: "idle", connected: false, following: false, itemId: null, hasNext: false, hasPrevious: false,
};

async function ask<T = void>(command: string, args?: InvokeArgs): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    const { code } = (typeof error === "object" && error !== null ? error : {}) as { code?: unknown };
    throw new TogetherError(PROBLEMS[String(code)] ?? "unknown");
  }
}

/** For what cannot fail in Rust. Problems come as events. */
function tell(command: string, args?: InvokeArgs): void {
  invoke(command, args).catch(() => undefined);
}

/** The groups of `src-tauri/src/together.rs`. After a reload this may be in one already. */
export async function loadTogether(): Promise<Together> {
  const listeners = new Set<(event: TogetherEvent) => void>();
  let status: TogetherStatus | null = null;
  const events = new Channel<TogetherEvent>((event) => {
    if (event.type === "status") status = event.status;
    listeners.forEach((listener) => listener(event));
  });
  const now = await ask<TogetherStatus | null>("together_events", { events }).catch(() => null);
  // An event may have been faster than the answer.
  status ??= now;
  return {
    groups: () => ask<TogetherGroup[]>("together_groups"),
    create: (name) => ask("create_group", { name }),
    join: (id) => ask("join_group", { id }),
    leave: () => tell("leave_group"),
    getStatus: () => status ?? OUTSIDE,
    giveUp: () => tell("give_up_title"),
    request: (request) => tell("group_request", { request }),
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}
