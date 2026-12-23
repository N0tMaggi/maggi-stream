import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { renderApp } from "../../test/renderApp.tsx";
import { safeReturnPath } from "./session.ts";

async function signIn(username: string, password: string) {
  const user = userEvent.setup();
  const name = await screen.findByLabelText("Username");
  await user.clear(name);
  await user.type(name, username);
  await user.clear(screen.getByLabelText("Password"));
  await user.type(screen.getByLabelText("Password"), password);
  await user.click(screen.getByRole("button", { name: "Sign in" }));
}

it("returns to the same page after the session has ended", async () => {
  const { api, router } = renderApp("/library/movies?genre=Drama");
  await screen.findByRole("heading", { name: "Movies" });

  api.expireSession();
  await userEvent.click(await screen.findByRole("button", { name: "Unplayed" }));
  await waitFor(() => expect(router.state.location.pathname).toBe("/sign-in"));

  await signIn("demo", "secret");
  await waitFor(() => expect(router.state.location.pathname).toBe("/library/movies"));
  expect(router.state.location.search).toBe("?genre=Drama&unplayed=1");
});

it.each([
  ["demo", "wrong", "Wrong username or password."],
  ["limited", "x", "Too many attempts. Wait a minute and try again."],
  ["offline", "x", "The Jellyfin server does not respond. Check that it is running and try again."],
])("explains a failed sign-in for %s", async (username, password, message) => {
  renderApp("/", { signedIn: false });
  await signIn(username, password);
  expect((await screen.findByRole("alert")).textContent).toBe(message);
});

describe("safeReturnPath", () => {
  it.each([
    ["/item/1?season=2", "/item/1?season=2"],
    [null, "/"],
    ["https://example.com", "/"],
    ["//example.com", "/"],
    ["/\\example.com", "/"],
    ["javascript:alert(1)", "/"],
    ["/sign-in", "/"],
  ])("turns %s into %s", (next, expected) => expect(safeReturnPath(next)).toBe(expected));
});
