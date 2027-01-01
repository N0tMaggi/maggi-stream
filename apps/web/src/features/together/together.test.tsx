import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { ApiError } from "@maggi-stream/core";
import { FakeTogether } from "../../dev/fakeTogether.ts";
import type { TogetherProblem } from "../../platform/platform.ts";
import { renderApp } from "../../test/renderApp.tsx";
import { en } from "../../i18n/en.ts";
import { de } from "../../i18n/de.ts";

const user = userEvent.setup({ pointerEventsCheck: 0 });
const slow = { timeout: 5000 };
const EVENING = { id: "evening", name: "Film night", participants: ["Anna", "Jonas", "Jonas"], itemId: "series-0-s1-e2", positionSeconds: 600 };

/** A film that plays in a group of its own. */
async function playInGroup(path = "/play/series-0-s1-e2") {
  const together = new FakeTogether({ available: [EVENING] });
  const app = renderApp(path, { together });
  await waitFor(() => expect(app.player()?.loaded).toHaveLength(1), slow);
  await act(() => together.create("Evening"));
  await waitFor(() => expect(app.player()?.media?.next).toBe(path.includes("series")), slow);
  return { ...app, together, film: app.player()! };
}

const openDialog = async () => {
  await user.click(await screen.findByRole("button", { name: /^Watch together/ }, slow));
  return screen.findByRole("dialog", { name: "Watch together" });
};

it("is not there where nobody can watch together", async () => {
  const { player } = renderApp("/play/movie-1");
  await waitFor(() => expect(player()?.loaded).toHaveLength(1), slow);
  expect(screen.queryByRole("button", { name: /Watch together/ })).toBeNull();
  await user.keyboard("g");
  expect(screen.queryByRole("dialog")).toBeNull();
  await user.keyboard("?");
  expect(within(await screen.findByRole("dialog")).queryByText("Watch together")).toBeNull();
});

it("lists the groups and joins one, which opens its film where the others are", async () => {
  const together = new FakeTogether({ available: [EVENING] });
  const { player, router } = renderApp("/", { together });
  const dialog = await openDialog();
  expect(await within(dialog).findByText("Film night")).toBeTruthy();
  expect(within(dialog).getByText("Anna, Jonas")).toBeTruthy();
  await user.click(within(dialog).getByRole("button", { name: "Join Film night" }));
  await waitFor(() => expect(router.state.location.pathname).toBe("/play/series-0-s1-e2"));
  await waitFor(() => expect(player()?.loaded.at(-1)).toMatchObject({ itemId: "series-0-s1-e2", startSeconds: 600 }), slow);
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("creates a group with a name that fits, from the keyboard", async () => {
  const together = new FakeTogether();
  const { player } = renderApp("/play/movie-1", { together });
  await waitFor(() => expect(player()?.loaded).toHaveLength(1), slow);
  await user.keyboard("g");
  const dialog = await screen.findByRole("dialog", { name: "Watch together" });
  expect(await within(dialog).findByText(/There is no group yet/)).toBeTruthy();
  const name = within(dialog).getByLabelText<HTMLInputElement>("Name");
  expect(name.value).toBe("demo's group");
  await user.clear(name);
  expect(within(dialog).getByRole<HTMLButtonElement>("button", { name: "Create group" }).disabled).toBe(true);
  await user.type(name, "  Ours {Enter}");
  expect(await within(dialog).findByRole("heading", { name: "Ours" })).toBeTruthy();
  expect(within(dialog).getByText("Playing")).toBeTruthy();
  expect(player()?.loaded).toHaveLength(1);
});

it("has a German name for every user", () => {
  expect(["Anna", "Max", "Jonas"].map(de.together.defaultName)).toEqual(["Annas Gruppe", "Max’ Gruppe", "Jonas’ Gruppe"]);
});

it.each(Object.entries(en.together.problems) as [TogetherProblem, string][])("explains the problem %s", async (problem, text) => {
  const together = new FakeTogether({ available: [EVENING] });
  renderApp("/", { together });
  const dialog = await openDialog();
  await within(dialog).findByText("Film night");
  together.failure = problem;
  await user.click(within(dialog).getByRole("button", { name: "Create group" }));
  await waitFor(() => expect(within(dialog).getAllByRole("alert").some((alert) => alert.textContent.includes(text))).toBe(true));
});

it("can ask for the groups again", async () => {
  const together = new FakeTogether({ available: [EVENING] });
  together.failure = "connection";
  renderApp("/", { together });
  const dialog = await openDialog();
  await within(dialog).findByText(en.together.problems.connection);
  together.failure = null;
  await user.click(within(dialog).getByRole("button", { name: "Try again" }));
  expect(await within(dialog).findByText("Film night")).toBeTruthy();
});

it("shows who is there, and somebody with two devices once", async () => {
  const { together } = await playInGroup();
  act(() => together.friend.join("Jonas"));
  expect(await screen.findByText("Jonas is watching too")).toBeTruthy();
  act(() => together.friend.join("Jonas"));
  const markup = "<img src=x onerror=alert(1)>".repeat(5);
  act(() => together.friend.join(markup));
  const dialog = await openDialog();
  const people = within(dialog).getAllByRole("listitem").map(({ textContent }) => textContent);
  expect(people).toEqual(["demo", "Jonas2 devices", markup]);
  expect(dialog.querySelector("img")).toBeNull();
  act(() => together.friend.leave(markup));
  expect(await screen.findByText(`${markup.slice(0, 40)}… has left`)).toBeTruthy();
});

it("sends every way to play, pause and jump to the group", async () => {
  const { together, film } = await playInGroup();
  const sent = vi.spyOn(together, "request").mockImplementation(() => undefined);
  const moved = [vi.spyOn(film, "play"), vi.spyOn(film, "pause"), vi.spyOn(film, "seek"), vi.spyOn(film, "load"), vi.spyOn(film, "setRate")];
  const last = () => sent.mock.calls.at(-1)?.[0];

  await user.click(screen.getByRole("button", { name: "Pause" }));
  expect(last()).toEqual({ type: "pause" });
  await user.click(screen.getByTestId("video-area"));
  await user.keyboard("k");
  act(() => film.onKey("pause"));
  act(() => film.onPopOut({ type: "togglePlay" }));
  expect(sent.mock.calls).toHaveLength(5);
  expect(sent.mock.calls.every(([request]) => request.type === "pause")).toBe(true);

  act(() => film.onPopOut({ type: "seek", seconds: 300 }));
  expect(last()).toEqual({ type: "seek", seconds: 300 });
  act(() => film.onKey("next"));
  expect(last()).toEqual({ type: "next" });
  await user.keyboard("n");
  await user.click(screen.getByRole("button", { name: /^Next episode/ }));
  expect(sent.mock.calls.slice(-3).every(([request]) => request.type === "next")).toBe(true);
  act(() => film.onKey("previous"));
  expect(last()).toEqual({ type: "previous" });
  moved.forEach((method) => expect(method).not.toHaveBeenCalled());
});

it("has one speed for everybody, but leaves volume alone", async () => {
  const { film, together } = await playInGroup();
  const setRate = vi.spyOn(film, "setRate");
  fireEvent.keyDown(document.body, { key: ">" });
  expect(await screen.findByText(en.together.sameSpeed)).toBeTruthy();
  expect(setRate).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Quality and speed" }));
  const menu = await screen.findByRole("menu");
  expect(within(menu).getByRole("menuitem", { name: en.together.sameSpeed }).getAttribute("aria-disabled")).toBe("true");
  expect(within(menu).queryByRole("menuitemradio", { name: "1.5×" })).toBeNull();
  await user.keyboard("{Escape}m");
  expect(film.getState().muted).toBe(true);
  expect(together.requests).toEqual([]);
});

it("offers what follows through the group, without a countdown", async () => {
  const { film, together, router } = await playInGroup();
  await act(() => film.seek(2680));
  const offer = await screen.findByRole("group", { name: "Next episode" });
  expect(within(offer).getByRole("button", { name: "Next episode" })).toBeTruthy();
  await act(() => film.seek(2699.9));
  const again = await screen.findByRole("button", { name: "Watch again" });
  expect(screen.queryByText(/Next episode in/)).toBeNull();
  // An official app may have shuffled the list, so no title is promised.
  expect(screen.queryByText("Orchard")).toBeNull();
  await user.click(again);
  expect(together.requests).toEqual([{ type: "seek", seconds: 0 }]);
  expect(film.getState().status).toBe("playing");
  expect(film.getState().positionSeconds).toBeLessThan(1);

  await act(() => film.seek(2699.9));
  await screen.findByRole("button", { name: "Watch again" });
  await user.click(screen.getAllByRole("button", { name: "Next episode" }).at(-1)!);
  expect(together.requests.at(-1)).toEqual({ type: "next" });
  await waitFor(() => expect(router.state.location.pathname).toBe("/play/series-0-s1-e3"));
});

it("starts a title where the group is, also the same one once more", async () => {
  // This film would be resumed at 2100 seconds.
  const { film, together, router } = await playInGroup("/play/movie-2");
  expect(film.loaded[0]?.startSeconds).toBe(2100);
  const length = () => film.loaded.length;
  for (const seconds of [0, 40, 40]) {
    const before = length();
    act(() => together.friend.does({ type: "open", itemId: "movie-2", startSeconds: seconds }));
    await waitFor(() => expect(length()).toBe(before + 1));
    expect(film.loaded.at(-1)).toMatchObject({ itemId: "movie-2", startSeconds: seconds });
  }
  expect(router.state.location).toMatchObject({ pathname: "/play/movie-2", search: "" });
  expect(film.destroyed).toBe(false);
  expect(router.state.historyAction).toBe("REPLACE");
});

it("opens titles of the group in the window of its own", async () => {
  const { film, together, router } = await playInGroup();
  await user.click(screen.getByRole("button", { name: "Show in its own window" }));
  await waitFor(() => expect(film.poppedOut).toBe(true));
  await waitFor(() => expect(router.state.location.pathname).toMatch(/^\/item\//));
  const path = router.state.location.pathname;

  act(() => together.friend.does({ type: "open", itemId: "movie-2", startSeconds: 30 }));
  await waitFor(() => expect(film.loaded.at(-1)).toMatchObject({ itemId: "movie-2", startSeconds: 30 }));
  act(() => together.friend.does({ type: "open", itemId: "movie-2", startSeconds: 30 }));
  await waitFor(() => expect(film.loaded).toHaveLength(3));
  expect(film.poppedOut).toBe(true);
  expect(router.state.location.pathname).toBe(path);

  act(() => film.onPopOut({ type: "return" }));
  await waitFor(() => expect(router.state.location.pathname).toBe("/play/movie-2"));
  await waitFor(() => expect(film.poppedOut).toBe(false));
  expect(film.loaded).toHaveLength(3);
  expect(film.destroyed).toBe(false);
});

it("closes the film when the group stops, in the page and in its own window", async () => {
  const first = await playInGroup("/play/movie-1");
  act(() => first.together.friend.stops());
  await waitFor(() => expect(first.film.destroyed).toBe(true));
  expect(first.router.state.location.pathname).toBe("/item/movie-1");

  act(() => first.together.friend.does({ type: "open", itemId: "movie-3", startSeconds: 0 }));
  await waitFor(() => expect(first.player()?.loaded.at(-1)?.itemId).toBe("movie-3"), slow);
  const film = first.player()!;
  await user.click(screen.getByRole("button", { name: "Show in its own window" }));
  await waitFor(() => expect(film.poppedOut).toBe(true));
  act(() => first.together.friend.stops());
  await waitFor(() => expect(film.destroyed).toBe(true));
  expect(first.router.state.location.pathname).toBe("/item/movie-1");
});

it("waits for the others and can start without them", async () => {
  const { film, together } = await playInGroup();
  act(() => together.friend.waits());
  const start = await screen.findByRole("button", { name: "Start anyway" });
  expect(start.closest("[role=status]")?.textContent).toContain("Waiting for the others");
  await user.click(start);
  expect(together.requests).toEqual([{ type: "play" }]);
  expect(film.getState().status).toBe("playing");
  await waitFor(() => expect(screen.queryByText("Waiting for the others")).toBeNull());

  act(() => together.setConnected(false));
  expect(await screen.findByText(en.together.notConnected)).toBeTruthy();
  act(() => together.setConnected(true));
  await waitFor(() => expect(screen.queryByText(en.together.notConnected)).toBeNull());

  act(() => together.setConnected(false));
  await user.click(await screen.findByRole("button", { name: "Leave group" }));
  await user.keyboard("k");
  expect(film.getState().status).toBe("paused");
});

it("does not go on by itself while the film plays alone in a group", async () => {
  const { film, together } = await playInGroup();
  act(() => together.giveUp());
  await act(() => film.seek(2699.9));
  expect(await screen.findByRole("button", { name: "Watch again" })).toBeTruthy();
  expect(screen.queryByText(/Next episode in/)).toBeNull();
});

it("offers to leave after the end when the connection is lost", async () => {
  const { film, together } = await playInGroup();
  act(() => together.setConnected(false));
  await act(() => film.seek(2699.9));
  await screen.findByRole("button", { name: "Watch again" });
  await user.click(await screen.findByRole("button", { name: "Leave group" }));
  expect(together.getStatus().group).toBeNull();
});

it("tells the group when the details of a title do not load", async () => {
  const { api, together } = await playInGroup();
  const giveUp = vi.spyOn(together, "giveUp");
  vi.spyOn(api, "item").mockRejectedValue(new ApiError("not-found", "x"));
  act(() => together.friend.does({ type: "open", itemId: "movie-3", startSeconds: 0 }));
  await waitFor(() => expect(giveUp).toHaveBeenCalled(), slow);
  expect(together.getStatus()).toMatchObject({ itemId: "movie-3", following: false });
});

it.each(["/", "/favorites", "/settings", "/item/movie-1"])("offers the way back to the film on %s", async (path) => {
  const { film, together, router } = await playInGroup();
  expect(screen.queryByText(en.together.notFollowing)).toBeNull();
  await act(() => router.navigate(path));
  await waitFor(() => expect(film.destroyed).toBe(true));
  const notice = (await screen.findByText(en.together.notFollowing)).closest<HTMLElement>("[role=status]")!;
  expect(within(notice).getByRole("button", { name: "Leave group" })).toBeTruthy();
  await user.click(within(notice).getByRole("button", { name: "Watch again" }));
  expect(together.requests).toEqual([{ type: "follow" }]);
  await waitFor(() => expect(router.state.location.pathname).toBe("/play/series-0-s1-e2"));
  expect(screen.queryByText(en.together.notFollowing)).toBeNull();
});

it("keeps the group when the player is closed, and comes back", async () => {
  const { film, together, router } = await playInGroup();
  await user.click(screen.getByRole("button", { name: "Back" }));
  await waitFor(() => expect(film.destroyed).toBe(true));
  const dialog = await openDialog();
  expect(within(dialog).getByText(en.together.notFollowing)).toBeTruthy();
  await user.click(within(dialog).getByRole("button", { name: "Watch again" }));
  await waitFor(() => expect(router.state.location.pathname).toBe("/play/series-0-s1-e2"));
  expect(together.requests).toEqual([{ type: "follow" }]);
});

it("goes on alone after leaving", async () => {
  const { film, together } = await playInGroup();
  const dialog = await openDialog();
  await user.click(within(dialog).getByRole("button", { name: "Leave group" }));
  expect(await within(dialog).findByRole("button", { name: "Create group" })).toBeTruthy();
  await user.click(within(dialog).getByRole("button", { name: "Close" }));
  await user.keyboard("k");
  expect(film.getState().status).toBe("paused");
  expect(together.requests).toEqual([]);
});

it("leaves the group when the session ends", async () => {
  const { api, together, router } = await playInGroup();
  api.expireSession();
  await act(() => router.navigate("/favorites"));
  await waitFor(() => expect(together.getStatus().group).toBeNull());
});

it("can be reached from the menu on a phone", async () => {
  renderApp("/", { together: new FakeTogether() });
  await user.click(await screen.findByRole("button", { name: "Open menu" }, slow));
  const menu = await screen.findByRole("dialog", { name: "Menu" });
  await user.click(within(menu).getByRole("button", { name: "Watch together" }));
  expect(await screen.findByRole("dialog", { name: "Watch together" })).toBeTruthy();
  expect(screen.queryByRole("dialog", { name: "Menu" })).toBeNull();
});
