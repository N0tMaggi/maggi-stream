import type { PlayerCapabilities } from "@maggi-stream/core";
import { render } from "@testing-library/react";
import { createMemoryRouter } from "react-router";
import { App } from "../app/App.tsx";
import { routes } from "../app/routes.tsx";
import { createFakeApi } from "../dev/fakeApi.ts";
import { FakePlayer, WEB_CAPABILITIES } from "../dev/fakePlayer.ts";
import type { FakeTogether } from "../dev/fakeTogether.ts";
import type { AppUpdates, CaptionModel, Platform, Preload, WindowControls } from "../platform/platform.ts";

interface Options {
  signedIn?: boolean;
  capabilities?: PlayerCapabilities;
  failures?: number;
  canManageSubtitles?: boolean;
  windowControls?: WindowControls | null;
  updates?: AppUpdates | null;
  captions?: CaptionModel | null;
  preload?: Preload | null;
  together?: FakeTogether | null;
}

/** Renders the real app and routes on top of the in-memory server and player. */
export function renderApp(path: string, {
  signedIn = true, capabilities = WEB_CAPABILITIES, failures = 0, canManageSubtitles = true, windowControls = null, updates = null,
  captions = null, preload = null, together = null,
}: Options = {}) {
  const api = createFakeApi({ signedIn, canManageSubtitles });
  const players: FakePlayer[] = [];
  const platform: Platform = {
    kind: "web",
    api,
    serverAddress: null,
    windowControls,
    updates,
    captions,
    preload,
    together,
    config: async () => ({ productName: "maggi-stream", serverName: "Test server" }),
    createPlayer: () => {
      const player = new FakePlayer(capabilities);
      player.failures = failures;
      together?.watch(player);
      players.push(player);
      return player;
    },
  };
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(<App platform={platform} router={router} />);
  return { api, router, player: () => players.at(-1) };
}
