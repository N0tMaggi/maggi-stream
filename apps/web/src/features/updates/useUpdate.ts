import { skipToken, useQuery, useQueryClient, type QueryClient } from "@tanstack/react-query";
import { UpdateError, type AppUpdates, type NewVersion, type UpdateProblem } from "../../platform/platform.ts";
import { settingsStore, useSettings } from "../settings/store.ts";

/** Leaves the start of the app to the things people are waiting for. */
export const CHECK_DELAY_MS = 5000;

export type UpdateStep =
  | { name: "idle" | "ready" | "installing" }
  | { name: "downloading"; percent: number }
  | { name: "failed"; problem: UpdateProblem };

const announcedKey = ["update"];
const stepKey = ["update-step"];
const IDLE: UpdateStep = { name: "idle" };

async function checkAfterStart(updates: AppUpdates): Promise<NewVersion | null> {
  await new Promise((resolve) => setTimeout(resolve, CHECK_DELAY_MS));
  return settingsStore.get().checkForUpdates ? updates.refresh() : null;
}

const problemOf = (error: unknown): UpdateProblem => (error instanceof UpdateError ? error.problem : "download");

async function install(updates: AppUpdates, show: (step: UpdateStep) => void) {
  show({ name: "installing" });
  try {
    // A film has been opened meanwhile: the notice offers it again afterwards.
    if (!(await updates.install())) show({ name: "ready" });
  } catch (error) {
    show({ name: "failed", problem: problemOf(error) });
  }
}

async function download(client: QueryClient, updates: AppUpdates) {
  const show = (step: UpdateStep) => client.setQueryData(stepKey, step);
  let latest = show({ name: "downloading", percent: 0 });
  // Once cancelled or started anew, this run has nothing to say any more.
  const isCurrent = () => client.getQueryData(stepKey) === latest;
  try {
    await updates.download((percent) => {
      if (isCurrent()) latest = show({ name: "downloading", percent });
    });
    if (isCurrent()) await install(updates, show);
  } catch (error) {
    if (isCurrent()) show({ name: "failed", problem: problemOf(error) });
  }
}

/** The way from a found version to the installed one. Goes on while the player replaces the shell. */
export function useUpdate(updates: AppUpdates) {
  const client = useQueryClient();
  const automatic = useSettings((settings) => settings.checkForUpdates);
  // Once per start: the answer is kept while the player replaces the shell.
  const { data: announced = null } = useQuery({
    queryKey: announcedKey,
    queryFn: () => checkAfterStart(updates),
    enabled: automatic,
    staleTime: Infinity,
    gcTime: Infinity,
    networkMode: "always",
  });
  const { data: step = IDLE } = useQuery<UpdateStep>({ queryKey: stepKey, queryFn: skipToken, staleTime: Infinity, gcTime: Infinity });
  const show = (next: UpdateStep) => client.setQueryData(stepKey, next);
  const cancel = () => {
    show(IDLE);
    void updates.cancel().catch(() => undefined);
  };
  return {
    /** The version to tell about, also with the check switched off once an update was started. */
    announced: automatic || step.name !== "idle" ? announced : null,
    step,
    start(found: NewVersion) {
      // From here on the notice shows the progress on every page.
      client.setQueryData(announcedKey, found);
      void download(client, updates);
    },
    install: () => void install(updates, show),
    cancel,
    dismiss() {
      cancel();
      client.setQueryData(announcedKey, null);
      void updates.dismiss().catch(() => undefined);
    },
  };
}
