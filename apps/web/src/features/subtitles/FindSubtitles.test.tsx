import { ApiError } from "@maggi-stream/core";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { WITHOUT_SUBTITLES } from "../../dev/fakeLibrary.ts";
import { renderApp } from "../../test/renderApp.tsx";
import { en } from "../../i18n/en.ts";
import { settingsStore, updatePlaybackDefaults } from "../settings/store.ts";
import * as newTrack from "./newTrack.ts";

const text = en.findSubtitles;
const user = userEvent.setup({ pointerEventsCheck: 0 });

beforeEach(() => updatePlaybackDefaults({ subtitleLanguage: "ger" }));

async function openPlayer(item = "movie-1", options?: Parameters<typeof renderApp>[1]) {
  const app = renderApp(`/play/${item}`, options);
  await waitFor(() => expect(app.player()?.loaded).toHaveLength(1), { timeout: 5000 });
  const player = app.player();
  if (!player) throw new Error("No player");
  return { ...app, player };
}

const openMenu = async () => {
  await user.click(await screen.findByRole("button", { name: "Audio and subtitles" }));
  return screen.findByRole("menu", { name: "Audio and subtitles" });
};

async function openDialog() {
  await user.click(within(await openMenu()).getByRole("menuitem", { name: text.find }));
  return screen.findByRole("dialog", { name: text.find });
}

it("downloads the chosen match and shows it at the same position", async () => {
  const { player, api } = await openPlayer();
  const search = vi.spyOn(api, "searchSubtitles");
  await player.seek(600);
  const dialog = await openDialog();
  const [best] = await within(dialog).findAllByRole("listitem");
  expect(search).toHaveBeenCalledWith("movie-1", "ger");
  expect(within(best!).getByText(text.exactMatch)).toBeTruthy();

  await user.click(within(best!).getByRole("button"));
  await waitFor(() => expect(player.loaded).toHaveLength(2), { timeout: 4000 });
  expect(player.loaded[1]).toMatchObject({ subtitleIndex: 5, audioIndex: 1, versionId: "movie-1-1080" });
  expect(player.loaded[1]?.startSeconds).toBeGreaterThanOrEqual(600);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(screen.getByText(text.added)).toBeTruthy();
});

it("offers the search openly when a title has no subtitles", async () => {
  await openPlayer(WITHOUT_SUBTITLES);
  await user.click(await screen.findByRole("button", { name: text.find }));
  expect(await screen.findByRole("dialog", { name: text.find })).toBeTruthy();
});

it("stays hidden without the permission", async () => {
  await openPlayer(WITHOUT_SUBTITLES, { canManageSubtitles: false });
  expect(within(await openMenu()).queryByRole("menuitem", { name: text.find })).toBeNull();
  expect(screen.queryByRole("button", { name: text.find })).toBeNull();
});

it("explains an empty answer and remembers the language", async () => {
  await openPlayer();
  const dialog = await openDialog();
  await user.selectOptions(within(dialog).getByRole("combobox", { name: text.language }), "fre");
  expect(await within(dialog).findByText(text.empty)).toBeTruthy();
  expect(settingsStore.get().subtitleSearchLanguage).toBe("fre");
});

it.each(["forbidden", "rate-limited", "unreachable", "unknown"] as const)("explains the problem %s", async (code) => {
  const { api, player } = await openPlayer();
  vi.spyOn(api, "downloadSubtitle").mockRejectedValue(new ApiError(code, ""));
  const dialog = await openDialog();
  await user.click((await within(dialog).findAllByRole("listitem"))[0]!.querySelector("button")!);
  expect(await within(dialog).findByText(text.problems[code])).toBeTruthy();
  expect(player.loaded).toHaveLength(1);
});

it("goes on waiting for a late track without a second download", async () => {
  const { api, player } = await openPlayer();
  const wait = vi.spyOn(newTrack, "waitForTrack").mockResolvedValueOnce(null);
  const download = vi.spyOn(api, "downloadSubtitle");
  const dialog = await openDialog();
  await user.click((await within(dialog).findAllByRole("listitem"))[0]!.querySelector("button")!);
  expect(await within(dialog).findByText(text.late)).toBeTruthy();
  await user.click(within(dialog).getByRole("button", { name: text.keepWaiting }));
  await waitFor(() => expect(player.loaded).toHaveLength(2), { timeout: 4000 });
  expect(download).toHaveBeenCalledTimes(1);
  wait.mockRestore();
});
