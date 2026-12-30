import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import { renderApp } from "../../test/renderApp.tsx";

async function popOut(path: string) {
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  const app = renderApp(path);
  await waitFor(() => expect(app.player()?.loaded).toHaveLength(1), { timeout: 5000 });
  const player = app.player()!;
  await user.click(screen.getByRole("button", { name: "Show in its own window" }));
  await waitFor(() => expect(app.router.state.location.pathname).toMatch(/^\/item\//));
  await waitFor(() => expect(player.poppedOut).toBe(true));
  return { ...app, player, user };
}

it("goes on in its own window while the pages change", async () => {
  const { player, router, api } = await popOut("/play/movie-1");
  await act(() => router.navigate("/settings"));
  await act(() => router.navigate("/"));
  expect(player.destroyed).toBe(false);
  expect(player.loaded).toHaveLength(1);
  expect(api.reports.some(({ kind }) => kind === "stopped")).toBe(false);
  expect(screen.queryByRole("button", { name: "Pause" })).toBeNull();

  // The keys of the player belong to the page again.
  fireEvent.keyDown(document.body, { key: " " });
  expect(player.getState().status).toBe("playing");
  act(() => player.onPopOut({ type: "togglePlay" }));
  expect(player.getState().status).toBe("paused");
  act(() => player.onPopOut({ type: "seek", seconds: 120 }));
  act(() => player.onPopOut({ type: "skip", seconds: -10 }));
  expect(player.getState().positionSeconds).toBe(110);
});

it("comes back without loading again, also with the play button of the same film", async () => {
  const { player, router } = await popOut("/play/movie-1");
  act(() => player.onPopOut({ type: "return" }));
  await waitFor(() => expect(router.state.location.pathname).toBe("/play/movie-1"));
  await waitFor(() => expect(player.poppedOut).toBe(false));
  expect(await screen.findByRole("button", { name: "Pause" })).toBeTruthy();

  await userEvent.click(screen.getByRole("button", { name: "Show in its own window" }));
  await waitFor(() => expect(player.poppedOut).toBe(true));
  await act(() => router.navigate("/play/movie-1"));
  await waitFor(() => expect(player.poppedOut).toBe(false));
  expect(player.loaded).toHaveLength(1);
  expect(player.destroyed).toBe(false);
});

it("starts from the beginning when asked to", async () => {
  const { player, router } = await popOut("/play/movie-1");
  await act(() => router.navigate("/play/movie-1?start=0"));
  await waitFor(() => expect(player.loaded).toHaveLength(2));
  expect(player.loaded[1]?.startSeconds).toBe(0);
});

it("plays another film in the page again", async () => {
  const { player, router } = await popOut("/play/movie-1");
  await act(() => router.navigate("/play/movie-2"));
  await waitFor(() => expect(player.loaded.at(-1)?.itemId).toBe("movie-2"));
  expect(player.poppedOut).toBe(false);
});

it("ends the film with its window", async () => {
  const { player, router, api } = await popOut("/play/movie-1");
  const path = router.state.location.pathname;
  act(() => player.onPopOut({ type: "close" }));
  await waitFor(() => expect(player.destroyed).toBe(true));
  await waitFor(() => expect(api.reports.at(-1)?.kind).toBe("stopped"));
  expect(router.state.location.pathname).toBe(path);
});

it("goes to the next episode without touching the page", async () => {
  const { player, router } = await popOut("/play/series-0-s1-e1");
  const path = router.state.location.pathname;
  await waitFor(() => expect(player.media?.next).toBe(true));
  act(() => player.onPopOut({ type: "next" }));
  await waitFor(() => expect(player.loaded.at(-1)?.itemId).toBe("series-0-s1-e2"));
  expect(player.poppedOut).toBe(true);
  expect(router.state.location.pathname).toBe(path);
});

it("brings a film that fails back into the page", async () => {
  const { player, router } = await popOut("/play/series-0-s1-e1");
  await waitFor(() => expect(player.media?.next).toBe(true));
  player.failures = 2;
  act(() => player.onPopOut({ type: "next" }));
  await waitFor(() => expect(router.state.location.pathname).toBe("/play/series-0-s1-e2"));
  expect(await screen.findByText("This title could not be played")).toBeTruthy();
});
