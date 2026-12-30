import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { UpdateError, type AppUpdates } from "../../platform/platform.ts";
import { renderApp } from "../../test/renderApp.tsx";
import { settingsStore } from "../settings/store.ts";
import { CHECK_DELAY_MS } from "./useUpdate.ts";

const FOUND = { version: "9.8.7", canInstall: true };

/** `download` runs until the test calls `finish` or `fail`. */
function fakeUpdates(found: typeof FOUND | null = FOUND) {
  let run = { report: (_percent: number) => {}, finish: () => {}, fail: (_error: Error) => {} };
  return {
    installed: "1.2.3",
    refresh: vi.fn(async () => found),
    check: vi.fn(async () => found),
    dismiss: vi.fn(async () => undefined),
    openPage: vi.fn(async () => undefined),
    download: vi.fn((report: (percent: number) => void) => new Promise<void>((finish, fail) => {
      run = { report, finish, fail };
    })),
    cancel: vi.fn(async () => undefined),
    install: vi.fn(async () => true),
    run: () => run,
  } satisfies AppUpdates & { run: unknown };
}

const button = (name: string) => screen.findByRole("button", { name });

async function announced(updates: AppUpdates) {
  const app = renderApp("/", { updates });
  await screen.findByRole("banner");
  await pass(CHECK_DELAY_MS);
  await waitFor(() => expect(notice()).toBeTruthy());
  return app;
}

const notice = () => screen.queryByText("Version 9.8.7 is available");
const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
});

afterEach(() => {
  vi.useRealTimers();
});

const setup = () => userEvent.setup({ advanceTimers: vi.advanceTimersByTime });

it("asks a few seconds after the start and offers a portable copy the download page", async () => {
  const updates = fakeUpdates({ ...FOUND, canInstall: false });
  renderApp("/", { updates });
  await screen.findByRole("banner");
  expect(updates.refresh).not.toHaveBeenCalled();
  await pass(CHECK_DELAY_MS);
  await waitFor(() => expect(notice()).toBeTruthy());
  await setup().click(screen.getByRole("button", { name: "Open download page" }));
  expect(updates.openPage).toHaveBeenCalledOnce();
  expect(screen.queryByRole("button", { name: "Update now" })).toBeNull();
});

it("hides after Later and does not ask again on another page", async () => {
  const updates = fakeUpdates();
  const { router } = renderApp("/", { updates });
  await screen.findByRole("banner");
  await pass(CHECK_DELAY_MS);
  await setup().click(await screen.findByRole("button", { name: "Later" }));
  expect(updates.dismiss).toHaveBeenCalledOnce();
  await waitFor(() => expect(notice()).toBeNull());
  await act(() => router.navigate("/favorites"));
  await pass(CHECK_DELAY_MS);
  expect(notice()).toBeNull();
  expect(updates.refresh).toHaveBeenCalledOnce();
});

it("stays out of the player and is back afterwards", async () => {
  const updates = fakeUpdates();
  const { api, router } = renderApp("/", { updates });
  await screen.findByRole("banner");
  const [movie] = (await api.items({ limit: 1, kinds: ["movie"] })).items;
  await act(() => router.navigate(`/play/${movie?.id}`));
  await waitFor(() => expect(screen.queryByRole("searchbox")).toBeNull());
  await pass(CHECK_DELAY_MS);
  await waitFor(() => expect(updates.refresh).toHaveBeenCalledOnce());
  expect(notice()).toBeNull();
  await act(() => router.navigate("/"));
  await waitFor(() => expect(notice()).toBeTruthy());
});

it("does not ask while the setting is off", async () => {
  settingsStore.update(() => ({ checkForUpdates: false }));
  const updates = fakeUpdates();
  renderApp("/", { updates });
  await screen.findByRole("banner");
  await pass(CHECK_DELAY_MS * 2);
  expect(updates.refresh).not.toHaveBeenCalled();
});

it("says nothing when there is no news", async () => {
  const updates = fakeUpdates(null);
  renderApp("/", { updates });
  await screen.findByRole("banner");
  await pass(CHECK_DELAY_MS);
  await waitFor(() => expect(updates.refresh).toHaveBeenCalledOnce());
  expect(screen.queryByRole("button", { name: "Later" })).toBeNull();
});

it("downloads after a click, shows the progress and installs", async () => {
  const updates = fakeUpdates();
  await announced(updates);
  expect(updates.download).not.toHaveBeenCalled();
  await setup().click(await button("Update now"));
  act(() => updates.run().report(42));
  await waitFor(() => expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("42"));
  expect(screen.queryByRole("button", { name: "Later" })).toBeNull();
  expect(updates.install).not.toHaveBeenCalled();
  await act(async () => updates.run().finish());
  expect(await screen.findByText("Installing. The app restarts in a moment.")).toBeTruthy();
  expect(updates.install).toHaveBeenCalledOnce();
});

it("cancels a download and ignores what still comes from it", async () => {
  const updates = fakeUpdates();
  await announced(updates);
  await setup().click(await button("Update now"));
  await setup().click(await button("Cancel"));
  expect(updates.cancel).toHaveBeenCalledOnce();
  await act(async () => {
    updates.run().report(80);
    updates.run().finish();
  });
  expect(await button("Update now")).toBeTruthy();
  expect(updates.install).not.toHaveBeenCalled();
});

it("says what went wrong and offers another try and the download page", async () => {
  const updates = fakeUpdates();
  await announced(updates);
  await setup().click(await button("Update now"));
  await act(async () => updates.run().fail(new UpdateError("damaged")));
  expect(await screen.findByText("The download could not be verified and was deleted.")).toBeTruthy();
  expect(await button("Open download page")).toBeTruthy();
  await setup().click(await button("Try again"));
  expect(updates.download).toHaveBeenCalledTimes(2);
});

it("does not interrupt a film that was opened during the download", async () => {
  const updates = fakeUpdates();
  updates.install.mockResolvedValueOnce(false);
  const { router } = await announced(updates);
  await setup().click(await button("Update now"));
  await act(() => router.navigate("/play/any"));
  await act(async () => updates.run().finish());
  await act(() => router.navigate("/"));
  await setup().click(await button("Install now"));
  expect(updates.install).toHaveBeenCalledTimes(2);
  expect(updates.download).toHaveBeenCalledOnce();
});
