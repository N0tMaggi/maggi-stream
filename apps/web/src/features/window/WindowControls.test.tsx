import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { WindowControls } from "../../platform/platform.ts";
import { renderApp } from "../../test/renderApp.tsx";

function fakeControls() {
  let maximized = false;
  let notify = () => {};
  return {
    isMaximized: () => maximized,
    subscribe: (listener: () => void) => {
      notify = listener;
      return () => undefined;
    },
    minimize: vi.fn(),
    toggleMaximize: vi.fn(() => {
      maximized = !maximized;
      notify();
    }),
    close: vi.fn(),
    startDrag: vi.fn(),
  } satisfies WindowControls;
}

const controlsGroup = () => screen.queryByRole("group", { name: "Window" });

afterEach(() => {
  Reflect.deleteProperty(document, "fullscreenElement");
});

it("shows no window buttons on the website and never grips the window", async () => {
  renderApp("/");
  const header = await screen.findByRole("banner");
  expect(controlsGroup()).toBeNull();
  expect(fireEvent.mouseDown(header, { clientY: 10, detail: 1 })).toBe(true);
});

it("minimizes, maximizes, restores and closes", async () => {
  const user = userEvent.setup();
  const windowControls = fakeControls();
  renderApp("/", { windowControls });
  await user.click(await screen.findByRole("button", { name: "Minimize" }));
  expect(windowControls.minimize).toHaveBeenCalledOnce();
  await user.click(screen.getByRole("button", { name: "Maximize" }));
  await user.click(await screen.findByRole("button", { name: "Restore" }));
  expect(await screen.findByRole("button", { name: "Maximize" })).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Close" }));
  expect(windowControls.close).toHaveBeenCalledOnce();
  expect(windowControls.startDrag).not.toHaveBeenCalled();
});

it("moves the window by empty header space only", async () => {
  const windowControls = fakeControls();
  renderApp("/", { windowControls });
  const header = await screen.findByRole("banner");
  const press = (element: Element, init: MouseEventInit) => fireEvent.mouseDown(element, { clientY: 10, detail: 1, ...init });

  press(screen.getByRole("searchbox"), {});
  press(screen.getByRole("button", { name: "Collapse sidebar" }), {});
  press(header, { button: 2 });
  press(header, { clientY: 80 });
  expect(windowControls.startDrag).not.toHaveBeenCalled();

  press(header, {});
  expect(windowControls.startDrag).toHaveBeenCalledOnce();
  press(header, { detail: 2 });
  expect(windowControls.toggleMaximize).toHaveBeenCalledOnce();
  expect(windowControls.startDrag).toHaveBeenCalledOnce();
});

it("is there on the sign-in screen and in the player, but not in full screen", async () => {
  const { router } = renderApp("/sign-in", { signedIn: false, windowControls: fakeControls() });
  await screen.findByRole("button", { name: "Sign in" });
  expect(controlsGroup()).toBeTruthy();
  await act(() => router.navigate("/"));
  expect(controlsGroup()).toBeTruthy();

  Object.defineProperty(document, "fullscreenElement", { configurable: true, value: document.documentElement });
  act(() => void document.dispatchEvent(new Event("fullscreenchange")));
  await waitFor(() => expect(controlsGroup()).toBeNull());
});
