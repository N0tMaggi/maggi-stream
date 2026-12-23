import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import { renderApp } from "../../test/renderApp.tsx";
import { settingsStore } from "../settings/store.ts";

async function openPlayer(options?: Parameters<typeof renderApp>[1]) {
  const app = renderApp("/play/movie-1", options);
  await waitFor(() => expect(app.player()?.loaded).toHaveLength(1), { timeout: 5000 });
  const player = app.player();
  if (!player) throw new Error("No player");
  return { ...app, player };
}

const openMenu = async () => {
  fireEvent.contextMenu(screen.getByTestId("video-area"));
  return screen.findByRole("menu", { name: "Picture" });
};

it("applies presets, single values and compare from the context menu", async () => {
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  const { player } = await openPlayer();

  await user.click(within(await openMenu()).getByRole("menuitemradio", { name: "Sharp" }));
  expect(player.enhance).toMatchObject({ engine: "custom", sharpen: 60 });

  await openMenu();
  screen.getByRole("menuitem", { name: "Detail" }).focus();
  await user.keyboard("{Enter}");
  (await screen.findByRole("menuitem", { name: /^Sharpen 60/ })).focus();
  await user.keyboard("{Enter}");
  await user.click(await screen.findByRole("menuitemradio", { name: "75" }));
  expect(player.enhance.sharpen).toBe(75);
  expect(settingsStore.get().picture).toMatchObject({ presetId: "sharp", settings: { sharpen: 75 } });

  await user.click(within(await openMenu()).getByRole("menuitemcheckbox", { name: "Compare split view" }));
  expect(player.compare).toBe(0.5);

  await user.click(within(await openMenu()).getByRole("menuitem", { name: "Reset picture" }));
  expect(player.enhance).toMatchObject({ engine: "native", sharpen: 0 });
  expect(player.compare).toBeNull();
});

it("turns on a preset for the comparison when the original is shown", async () => {
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  const { player } = await openPlayer();
  expect(player.enhance.engine).toBe("native");
  await user.click(within(await openMenu()).getByRole("menuitemcheckbox", { name: "Compare split view" }));
  expect(player.enhance).toMatchObject({ engine: "custom", sharpen: 30 });
  expect(player.compare).toBe(0.5);
  expect(await screen.findByText(/Compared with the preset Balanced/)).toBeTruthy();
});

it("changes the picture live from the panel and saves an own preset", async () => {
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  const { player } = await openPlayer();
  await user.keyboard("p");
  const panel = await screen.findByRole("complementary", { name: "Picture settings" });
  expect(within(panel).getByText(/NVIDIA app/)).toBeTruthy();
  expect(within(panel).queryByText("RTX HDR")).toBeNull();

  await user.click(within(panel).getByRole("button", { name: "Switch to Custom" }));
  fireEvent.change(within(panel).getByRole("slider", { name: "Sharpen" }), { target: { value: "33" } });
  expect(player.enhance).toMatchObject({ engine: "custom", sharpen: 33 });

  await user.click(within(panel).getByRole("button", { name: "Save as preset" }));
  await user.type(await screen.findByLabelText("Name"), "Evening");
  await user.click(screen.getByRole("button", { name: "Save preset" }));
  expect(settingsStore.get().ownPresets).toMatchObject([{ name: "Evening", settings: { sharpen: 33 } }]);

  fireEvent.doubleClick(within(panel).getByRole("slider", { name: "Sharpen" }));
  expect(player.enhance.sharpen).toBe(33);
});

it("changes the picture format with the Driver engine and keeps it across presets", async () => {
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  const { player } = await openPlayer();
  await user.keyboard("p");
  const panel = await screen.findByRole("complementary", { name: "Picture settings" });
  fireEvent.change(within(panel).getByRole("slider", { name: "Zoom" }), { target: { value: "1.25" } });
  expect(player.enhance).toMatchObject({ engine: "native", zoom: 1.25 });
  expect(within(panel).queryByText(/Changed from/)).toBeNull();

  await user.click(within(panel).getByRole("button", { name: "Sharp" }));
  expect(player.enhance).toMatchObject({ engine: "custom", sharpen: 60, zoom: 1.25 });
  await user.click(within(panel).getByRole("button", { name: "Reset picture" }));
  expect(player.enhance).toMatchObject({ engine: "native", sharpen: 0, zoom: 1 });
});

it("explains why the custom engine cannot run", async () => {
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  settingsStore.update(({ picture }) => ({ picture: { ...picture, settings: { ...picture.settings, engine: "custom" } } }));
  await openPlayer({
    capabilities: {
      target: "webgpu", customPipeline: false, customPipelineReason: "no-webgpu",
      rtxSuperResolution: false, rtxHdr: false, compare: false,
    },
  });
  await user.keyboard("p");
  expect(await screen.findByText(/no WebGPU\. Only the picture format still applies/)).toBeTruthy();
  expect(screen.getByRole<HTMLInputElement>("slider", { name: "Sharpen" }).disabled).toBe(true);
});

it("shows a useful error after both attempts failed", async () => {
  renderApp("/play/movie-1", { failures: 2 });
  expect(await screen.findByText("This title could not be played", undefined, { timeout: 5000 })).toBeTruthy();
  expect(screen.getByText("The video could not be decoded.")).toBeTruthy();
});

it("removes the player when leaving", async () => {
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  const { player, router, api } = await openPlayer();
  await user.click(screen.getByRole("button", { name: "Back" }));
  await waitFor(() => expect(router.state.location.pathname).toBe("/item/movie-1"));
  await waitFor(() => expect(player.destroyed).toBe(true));
  await waitFor(() => expect(api.reports.at(-1)?.kind).toBe("stopped"));
});

it("pauses with Space after a click, but lets keyboard users press buttons with it", async () => {
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  const { player } = await openPlayer();
  await user.click(screen.getByRole("button", { name: "Mute" }));
  await user.keyboard(" ");
  expect(player.getState()).toMatchObject({ status: "paused", muted: true });

  await user.tab();
  screen.getByRole("button", { name: "Unmute" }).focus();
  await user.keyboard(" ");
  expect(player.getState()).toMatchObject({ status: "paused", muted: false });
});
