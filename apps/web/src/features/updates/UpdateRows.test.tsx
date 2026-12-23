import { act, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import type { AppUpdates } from "../../platform/platform.ts";
import { renderApp } from "../../test/renderApp.tsx";
import { settingsStore } from "../settings/store.ts";

const updatesWith = (check: AppUpdates["check"]) => ({
  installed: "1.2.3",
  refresh: async () => null,
  check,
  dismiss: async () => undefined,
  openPage: vi.fn(async () => undefined),
  download: vi.fn(() => new Promise<void>(() => {})),
  cancel: async () => undefined,
  install: async () => true,
}) satisfies AppUpdates;

it("has nothing about versions on the website", async () => {
  renderApp("/settings");
  await screen.findByRole("region", { name: "General" });
  expect(screen.queryByRole("switch", { name: "Check for new versions" })).toBeNull();
});

it("shows the installed version and switches the check off", async () => {
  renderApp("/settings", { updates: updatesWith(async () => null) });
  expect(await screen.findByText("Version 1.2.3")).toBeTruthy();
  await userEvent.click(screen.getByRole("switch", { name: "Check for new versions" }));
  expect(settingsStore.get().checkForUpdates).toBe(false);
});

it("says when there is nothing new", async () => {
  renderApp("/settings", { updates: updatesWith(async () => null) });
  await userEvent.click(await screen.findByRole("button", { name: "Check now" }));
  expect(await screen.findByText("There is no newer version.")).toBeTruthy();
});

it("says when the check failed and allows another try", async () => {
  const check = vi.fn<AppUpdates["check"]>().mockRejectedValueOnce(new Error("offline")).mockResolvedValueOnce({ version: "2.0.0", canInstall: false });
  const updates = updatesWith(check);
  renderApp("/settings", { updates });
  await userEvent.click(await screen.findByRole("button", { name: "Check now" }));
  expect(await screen.findByText("Could not check for new versions. Try again later.")).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: "Check now" }));
  expect(await screen.findByText("Version 2.0.0 is available")).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: "Open download page" }));
  expect(updates.openPage).toHaveBeenCalledOnce();
});

it("shows the update here only and keeps it with the automatic check switched off", async () => {
  settingsStore.update(() => ({ checkForUpdates: false }));
  const updates = updatesWith(async () => ({ version: "2.0.0", canInstall: true }));
  const { router } = renderApp("/settings", { updates });
  await userEvent.click(await screen.findByRole("button", { name: "Check now" }));
  await userEvent.click(await screen.findByRole("button", { name: "Update now" }));
  expect(updates.download).toHaveBeenCalledOnce();
  expect(screen.getAllByRole("progressbar")).toHaveLength(1);
  await act(() => router.navigate("/"));
  expect(screen.getAllByRole("progressbar")).toHaveLength(1);
});
