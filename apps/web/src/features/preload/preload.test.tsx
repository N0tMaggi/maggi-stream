import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { createFakePreload } from "../../dev/fakePlatform.ts";
import type { Preload, PreloadedFilm } from "../../platform/platform.ts";
import { renderApp } from "../../test/renderApp.tsx";
import { updatePlaybackDefaults } from "../settings/store.ts";

const user = userEvent.setup({ pointerEventsCheck: 0 });
const slow = { timeout: 5000 };

afterEach(() => updatePlaybackDefaults({ preloadEpisodes: 0, preloadGigabytes: 20, maxBitrate: null }));

const film = (itemId: string): PreloadedFilm => ({ itemId, seasonId: "s", title: "", percent: 100, done: true, keep: false });

const holding = (films: PreloadedFilm[], bytes = 0): Preload => ({
  ...createFakePreload(), status: async () => ({ bytes, films, seasons: [], problem: null }),
});

it("tells the app what the settings say, and nothing to load with a quality limit", async () => {
  const configure = vi.fn(async () => undefined);
  updatePlaybackDefaults({ preloadEpisodes: 2, preloadGigabytes: 50 });
  renderApp("/settings", { preload: { ...createFakePreload(), configure } });
  await waitFor(() => expect(configure).toHaveBeenLastCalledWith({ episodes: 2, limitBytes: 50 * 1024 ** 3 }));
  updatePlaybackDefaults({ maxBitrate: 4_000_000 });
  await waitFor(() => expect(configure).toHaveBeenLastCalledWith({ episodes: 0, limitBytes: 50 * 1024 ** 3 }));
  expect(await screen.findByText(/Only works with original quality/)).toBeTruthy();
});

it("shows what is in use and deletes it", async () => {
  const clear = vi.fn(async () => undefined);
  renderApp("/settings", { preload: { ...holding([film("a")], 3 * 1024 ** 3), clear } });
  expect(await screen.findByText("3 GB in use.", {}, slow)).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Delete all" }));
  expect(clear).toHaveBeenCalledOnce();
});

it("offers nothing where episodes cannot be kept", async () => {
  renderApp("/settings");
  await screen.findByRole("heading", { name: "Playback" }, slow);
  expect(screen.queryByText("Load the next episodes early")).toBeNull();
});

it("loads a season, shows how far it is and removes it", async () => {
  renderApp("/item/series-1", { preload: createFakePreload({ step: 100 }) });
  await user.click(await screen.findByRole("button", { name: "Load season" }, slow));
  expect(await screen.findByText(/\d of 3 loaded/, {}, slow)).toBeTruthy();
  expect((await screen.findAllByText("On this PC", {}, slow)).length).toBeGreaterThan(0);
  await user.click(screen.getByRole("button", { name: "Delete from this PC" }));
  expect(await screen.findByRole("button", { name: "Load season" }, slow)).toBeTruthy();
  expect(screen.queryByText("On this PC")).toBeNull();
});

it.each([[true, undefined], [false, 4_000_000]])("a stored film (%s) is played with the limit %s", async (stored, limit) => {
  updatePlaybackDefaults({ maxBitrate: 4_000_000 });
  const { api, player } = renderApp("/play/movie-1", { preload: holding(stored ? [film("movie-1")] : []) });
  const playback = vi.spyOn(api, "playback");
  await waitFor(() => expect(player()?.loaded).toHaveLength(1), slow);
  expect(playback.mock.calls[0]?.[0].maxBitrate).toBe(limit);
});
