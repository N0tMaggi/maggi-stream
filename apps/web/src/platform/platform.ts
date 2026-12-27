import type { MediaApi, PlayerBackend } from "@maggi-stream/core";
import { createContext, use } from "react";

export interface AppConfig {
  productName: string;
  serverName: string;
}

export type AddressProblem =
  | "empty" | "scheme" | "credentials" | "invalid" | "exposed" | "redirected" | "no-answer" | "no-answer-https"
  | "not-jellyfin" | "not-saved" | "unknown";

/** Why an address was not accepted. The UI has a text for every problem. */
export class AddressError extends Error {
  readonly problem: AddressProblem;
  /** The address the problem is about: the one that was tried, or the target of a redirect. */
  readonly address: string;

  constructor(problem: AddressProblem, address: string) {
    super(problem);
    this.name = "AddressError";
    this.problem = problem;
    this.address = address;
  }
}

/** Only for platforms where the person picks the Jellyfin server. */
export interface ServerAddress {
  get(): string | null;
  /** Checks and stores the address. Rejects with an `AddressError`. */
  set(address: string): Promise<void>;
}

/** Only for platforms whose window has no title bar of its own. */
export interface WindowControls {
  isMaximized(): boolean;
  /** Calls back when `isMaximized()` has changed. Returns the function to stop. */
  subscribe(listener: () => void): () => void;
  minimize(): void;
  toggleMaximize(): void;
  close(): void;
  /** Moves the window with the pointer. To be called while the main button is held down. */
  startDrag(): void;
}

export interface NewVersion {
  version: string;
  /** False for a copy without a setup, which has to be replaced by hand. */
  canInstall: boolean;
}

export type UpdateProblem = "download" | "damaged" | "disk" | "setup";

/** Why an update did not work. The UI has a text for every problem. */
export class UpdateError extends Error {
  readonly problem: UpdateProblem;

  constructor(problem: UpdateProblem) {
    super(problem);
    this.name = "UpdateError";
    this.problem = problem;
  }
}

/** Only for apps people install themselves. Downloads nothing before `download`. */
export interface AppUpdates {
  /** The version of this app. */
  readonly installed: string;
  /** Asks at most once a day and never rejects. Returns the version to announce, `null` also after `dismiss`. */
  refresh(): Promise<NewVersion | null>;
  /** Asks now, also returns a dismissed version. Rejects when there is no usable answer. */
  check(): Promise<NewVersion | null>;
  /** Stops announcing the version found last. */
  dismiss(): Promise<void>;
  /** Shows the download page of the version found last in the browser. */
  openPage(): Promise<void>;
  /** Downloads and verifies the version found last. Rejects with an `UpdateError`. */
  download(onPercent: (percent: number) => void): Promise<void>;
  /** Stops `download` and forgets what it has stored. */
  cancel(): Promise<void>;
  /** Installs the download and restarts the app. Returns false while a film is open. */
  install(): Promise<boolean>;
}

export type CaptionModelProblem = "download" | "damaged" | "disk";

/** Why the model could not be downloaded. The UI has a text for every problem. */
export class CaptionModelError extends Error {
  readonly problem: CaptionModelProblem;

  constructor(problem: CaptionModelProblem) {
    super(problem);
    this.name = "CaptionModelError";
    this.problem = problem;
  }
}

/** What the app needs to make subtitles from sound. Downloads nothing before `download`. */
export interface CaptionModel {
  /** Size of the download. */
  readonly bytes: number;
  isInstalled(): Promise<boolean>;
  /** Goes on where the last attempt ended. Rejects with a `CaptionModelError`. */
  download(onPercent: (percent: number) => void): Promise<void>;
  /** Stops `download`. */
  cancel(): Promise<void>;
  remove(): Promise<void>;
}

export type PreloadProblem = "space" | "connection" | "disk";

export interface PreloadedFilm {
  itemId: string;
  seasonId: string;
  title: string;
  percent: number;
  done: boolean;
  /** Belongs to a season somebody asked for. */
  keep: boolean;
}

export interface PreloadStatus {
  /** What everything takes up on the disk. */
  bytes: number;
  films: PreloadedFilm[];
  /** Seasons that have been asked for, but whose episodes are not known yet. */
  seasons: string[];
  problem: PreloadProblem | null;
}

/** Loads episodes before they are played. The player uses them by itself. */
export interface Preload {
  /** Nothing is loaded before the first call. */
  configure(settings: { episodes: number; limitBytes: number }): Promise<void>;
  status(): Promise<PreloadStatus>;
  /** Without the episodes that have been watched. */
  loadSeason(seriesId: string, seasonId: string): Promise<void>;
  removeSeason(seasonId: string): Promise<void>;
  clear(): Promise<void>;
}

export type PlayerStartProblem = "mpv-missing" | "mpv-too-old" | "unknown";

/** Why `mount` of a player did not work. The UI has a text for every problem. */
export class PlayerStartError extends Error {
  readonly problem: PlayerStartProblem;

  constructor(problem: PlayerStartProblem) {
    super(problem);
    this.name = "PlayerStartError";
    this.problem = problem;
  }
}

export interface PlayerOptions {
  /** To be called when `capabilities()` would answer differently, for example after loading an HDR file. */
  onCapabilitiesChange(): void;
}

/** Everything that differs between the website and the desktop app. */
export interface Platform {
  readonly kind: "web" | "desktop";
  readonly api: MediaApi;
  /** `null` when the operator has fixed the server, as on the website. */
  readonly serverAddress: ServerAddress | null;
  /** `null` when something else, such as the browser, draws the window frame. */
  readonly windowControls: WindowControls | null;
  /** `null` when the operator updates the app, as on the website. */
  readonly updates: AppUpdates | null;
  /** `null` where subtitles cannot be made from sound. If set, players have `setCaptions`. */
  readonly captions: CaptionModel | null;
  /** `null` where nothing can be kept, as on the website. */
  readonly preload: Preload | null;
  config(): Promise<AppConfig>;
  /** A new surface per call. May be async so that the player code loads on demand. */
  createPlayer(options: PlayerOptions): PlayerBackend | Promise<PlayerBackend>;
}

export const PlatformContext = createContext<Platform | null>(null);

export function usePlatform(): Platform {
  const platform = use(PlatformContext);
  if (!platform) throw new Error("PlatformContext is missing");
  return platform;
}

export function useApi(): MediaApi {
  return usePlatform().api;
}
