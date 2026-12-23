import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import type { AppUpdates } from "../../platform/platform.ts";
import { renderApp } from "../../test/renderApp.tsx";
import { settingsStore } from "./store.ts";

const updatesWith = (check: AppUpdates["check"]) => ({
  installed: "1.2.3",
  refresh: async () => null,
  check,
  dismiss: async () => undefined,
  openPage: vi.fn(async () => undefined),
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
  const check = vi.fn<AppUpdates["check"]>().mockRejectedValueOnce(new Error("offline")).mockResolvedValueOnce("2.0.0");
  const updates = updatesWith(check);
  renderApp("/settings", { updates });
  await userEvent.click(await screen.findByRole("button", { name: "Check now" }));
  expect(await screen.findByText("Could not check for new versions. Try again later.")).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: "Check now" }));
  expect(await screen.findByText("Version 2.0.0 is available")).toBeTruthy();
  await userEvent.click(screen.getByRole("button", { name: "Open download page" }));
  expect(updates.openPage).toHaveBeenCalledOnce();
});
