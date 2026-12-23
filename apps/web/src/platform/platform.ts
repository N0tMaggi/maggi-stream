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

/** Only for apps people install themselves. Tells about new versions, installs nothing. */
export interface AppUpdates {
  /** The version of this app. */
  readonly installed: string;
  /** Asks at most once a day and never rejects. Returns the version to announce, `null` also after `dismiss`. */
  refresh(): Promise<string | null>;
  /** Asks now, also returns a dismissed version. Rejects when there is no usable answer. */
  check(): Promise<string | null>;
  /** Stops announcing the version found last. */
  dismiss(): Promise<void>;
  /** Shows the download page of the version found last in the browser. */
  openPage(): Promise<void>;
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
