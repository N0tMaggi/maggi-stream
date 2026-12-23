import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { AppUpdates } from "../../platform/platform.ts";
import { renderApp } from "../../test/renderApp.tsx";
import { settingsStore } from "../settings/store.ts";
import { CHECK_DELAY_MS } from "./UpdateNotice.tsx";

const fakeUpdates = (latest: string | null = "9.8.7") => ({
  installed: "1.2.3",
  refresh: vi.fn(async () => latest),
  check: vi.fn(async () => latest),
  dismiss: vi.fn(async () => undefined),
  openPage: vi.fn(async () => undefined),
}) satisfies AppUpdates;

const notice = () => screen.queryByText("Version 9.8.7 is available");
const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
});

afterEach(() => {
  vi.useRealTimers();
});

const setup = () => userEvent.setup({ advanceTimers: vi.advanceTimersByTime });

it("asks a few seconds after the start and offers the download page", async () => {
  const updates = fakeUpdates();
  renderApp("/", { updates });
  await screen.findByRole("banner");
  expect(updates.refresh).not.toHaveBeenCalled();
  await pass(CHECK_DELAY_MS);
  await waitFor(() => expect(notice()).toBeTruthy());
  await setup().click(screen.getByRole("button", { name: "Open download page" }));
  expect(updates.openPage).toHaveBeenCalledOnce();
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
  await waitFor(() => expect(screen.queryByRole("banner")).toBeNull());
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
