import type { AppUpdates, CaptionModel, Platform, Preload, PreloadedFilm } from "../platform/platform.ts";
import { createFakeApi } from "./fakeApi.ts";
import { FakePlayer } from "./fakePlayer.ts";
import { createDevTogether } from "./fakeTogether.ts";

function createFakeUpdates(latest: string): AppUpdates {
  let dismissed = false;
  let cancelled = false;
  const found = { version: latest, canInstall: true };
  return {
    installed: "0.1.0",
    refresh: async () => (dismissed ? null : found),
    check: async () => found,
    dismiss: async () => {
      dismissed = true;
    },
    openPage: async () => undefined,
    async download(onPercent) {
      cancelled = false;
      for (let percent = 0; percent <= 100 && !cancelled; percent += 4) {
        onPercent(percent);
        await new Promise((resolve) => setTimeout(resolve, 150));
      }
    },
    cancel: async () => {
      cancelled = true;
    },
    install: async () => !location.pathname.startsWith("/play/"),
  };
}

export function createFakeCaptionModel({ installed = false, delayMs = 150 } = {}): CaptionModel {
  let cancelled = false;
  return {
    bytes: 1_172_224_704,
    isInstalled: async () => installed,
    async download(onPercent) {
      cancelled = false;
      for (let percent = 0; percent <= 100 && !cancelled; percent += 4) {
        onPercent(percent);
        await new Promise((resolve) => setTimeout(resolve, delayMs));
      }
      installed = !cancelled;
    },
    cancel: async () => {
      cancelled = true;
    },
    remove: async () => {
      installed = false;
    },
  };
}

/** Loads three episodes of every season it is asked for. */
export function createFakePreload({ step = 10 } = {}): Preload {
  let films: PreloadedFilm[] = [];
  return {
    configure: async () => undefined,
    async status() {
      const next = films.find((film) => !film.done);
      films = films.map((film) => {
        const percent = film === next ? Math.min(100, film.percent + step) : film.percent;
        return { ...film, percent, done: percent === 100 };
      });
      return { bytes: films.reduce((sum, { percent }) => sum + percent * 20_000_000, 0), films, seasons: [], problem: null };
    },
    async loadSeason(seriesId, seasonId) {
      const episodes = await createFakeApi().episodes(seriesId, seasonId);
      const missing = episodes.slice(0, 3).filter(({ id }) => !films.some(({ itemId }) => itemId === id));
      films = [...films, ...missing.map(({ id, title }) => ({ itemId: id, seasonId, title, percent: 0, done: false, keep: true }))];
    },
    async removeSeason(seasonId) {
      films = films.filter((film) => film.seasonId !== seasonId);
    },
    clear: async () => {
      films = [];
    },
  };
}

export function createFakePlatform(): Platform {
  const together = createDevTogether();
  const newVersion = import.meta.env.VITE_FAKE_UPDATE;
  return {
    kind: "web",
    api: createFakeApi({ delayMs: 250 }),
    serverAddress: null,
    windowControls: null,
    updates: newVersion ? createFakeUpdates(newVersion) : null,
    captions: createFakeCaptionModel(),
    preload: createFakePreload(),
    together,
    config: async () => ({ productName: "maggi-stream", serverName: "Demo server" }),
    createPlayer: () => {
      const player = new FakePlayer();
      together.watch(player);
      return player;
    },
  };
}
