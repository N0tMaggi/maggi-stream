import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { createFakeCaptionModel } from "../../dev/fakePlatform.ts";
import { CaptionModelError } from "../../platform/platform.ts";
import { renderApp } from "../../test/renderApp.tsx";
import { chooseCaptions } from "./choice.ts";

afterEach(() => chooseCaptions({ id: "", seriesId: null }, null));

const user = userEvent.setup({ pointerEventsCheck: 0 });

async function openPlayer(captions = createFakeCaptionModel({ installed: true })) {
  const app = renderApp("/play/movie-1", { captions });
  await waitFor(() => expect(app.player()?.loaded).toHaveLength(1), { timeout: 5000 });
  const player = app.player();
  if (!player) throw new Error("No player");
  return { ...app, player };
}

async function subtitles() {
  await user.click(screen.getByRole("button", { name: "Audio and subtitles" }));
  return within(await screen.findByRole("group", { name: "Subtitles" }));
}

const choose = async (name: string) => user.click((await subtitles()).getByRole("menuitemradio", { name }));

it("offers nothing where the app cannot make subtitles", async () => {
  const { player } = renderApp("/play/movie-1");
  await waitFor(() => expect(player()?.loaded).toHaveLength(1), { timeout: 5000 });
  expect((await subtitles()).queryByRole("menuitemradio", { name: "German (AI)" })).toBeNull();
  expect(player()?.captions).toBeNull();
});

it("switches between made subtitles, those of the film and none", async () => {
  const { player } = await openPlayer();
  await choose("English");
  await waitFor(() => expect(player.loaded.at(-1)?.subtitleIndex).toBe(3));

  await choose("German (AI)");
  await waitFor(() => expect(player.captions).toBe("de"));
  expect(player.loaded.at(-1)?.subtitleIndex).toBeNull();
  expect(await screen.findByText(/^Writing subtitles/)).toBeTruthy();
  expect((await subtitles()).getByRole("menuitemradio", { name: "German (AI)" }).getAttribute("aria-checked")).toBe("true");
  await user.keyboard("{Escape}");

  const loads = player.loaded.length;
  await choose("Off");
  await waitFor(() => expect(player.captions).toBeNull());
  expect(player.loaded).toHaveLength(loads);

  await choose("English (AI)");
  await waitFor(() => expect(player.captions).toBe("en"));
  act(() => player.onCaptions("failed"));
  expect(await screen.findByText(/^The AI subtitles have stopped/)).toBeTruthy();
  await user.keyboard("c");
  await waitFor(() => expect(player.captions).toBeNull());
});

it("asks before the download and starts afterwards", async () => {
  const model = createFakeCaptionModel({ delayMs: 5 });
  const download = vi.spyOn(model, "download");
  const { player } = await openPlayer(model);
  await choose("German (AI)");
  const dialog = within(await screen.findByRole("dialog", { name: "AI subtitles" }));
  expect(dialog.getByText(/1\.1 GB/)).toBeTruthy();
  expect(download).not.toHaveBeenCalled();
  await user.click(dialog.getAllByRole("button", { name: "Cancel" })[0]!);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(player.captions).toBeNull();

  await choose("German (AI)");
  await user.click(await screen.findByRole("button", { name: "Download" }));
  await waitFor(() => expect(player.captions).toBe("de"));
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("stops a download and explains a failed one", async () => {
  const model = createFakeCaptionModel({ delayMs: 20 });
  const cancel = vi.spyOn(model, "cancel");
  const { player } = await openPlayer(model);
  await choose("German (AI)");
  await user.click(await screen.findByRole("button", { name: "Download" }));
  expect(await screen.findByRole("progressbar")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Cancel" }));
  expect(cancel).toHaveBeenCalledOnce();

  vi.spyOn(model, "download").mockRejectedValueOnce(new CaptionModelError("disk"));
  await choose("German (AI)");
  await user.click(await screen.findByRole("button", { name: "Download" }));
  expect((await screen.findByRole("alert")).textContent).toMatch(/enough free space/);
  expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
  expect(player.captions).toBeNull();
});

it("removes the model in the settings", async () => {
  renderApp("/settings", { captions: createFakeCaptionModel({ installed: true }) });
  await user.click(await screen.findByRole("button", { name: "Remove model" }));
  expect(await screen.findByText(/the app downloads a language model/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Remove model" })).toBeNull();
});
