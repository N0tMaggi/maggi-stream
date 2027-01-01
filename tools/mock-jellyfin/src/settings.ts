import type { Clock } from "./clock.ts";
import { VERSIONS } from "./sync-play-versions.ts";
import type { Rules, VersionName } from "./sync-play-versions.ts";

/** Trouble on request, for tests. Without any change the server behaves normally. */
export interface SettingValues {
  /** Which Jellyfin to behave like. */
  version: VersionName;
  /** How far the clock of the server is ahead. */
  clockShiftMs: number;
  /** Messages on web sockets come later, by this much and up to the jitter on top. Their order stays. */
  messageDelayMs: number;
  messageJitterMs: number;
  /** The same for `/SyncPlay/*` and `/GetUtcTime`, on the way to the server and back. */
  requestDelayMs: number;
  requestJitterMs: number;
  responseDelayMs: number;
  /** A connection without `KeepAlive` for this long is lost. */
  keepAliveSeconds: number;
  /** How long a group waits for a member, 0 for ever. Only for versions that give up at all. */
  groupWaitSeconds: number;
  /** Answers new web sockets with 503. */
  refusesSockets: boolean;
}

const DEFAULTS: Readonly<SettingValues> = {
  version: "12.4", clockShiftMs: 0, messageDelayMs: 0, messageJitterMs: 0, requestDelayMs: 0, requestJitterMs: 0, responseDelayMs: 0,
  keepAliveSeconds: 60, groupWaitSeconds: 30, refusesSockets: false,
};
const PREFIX = "MOCK_JELLYFIN_";

/** `clockShiftMs` is `MOCK_JELLYFIN_CLOCK_SHIFT_MS`. */
const variableOf = (name: string): string => PREFIX + name.replace(/[A-Z]/g, (letter) => `_${letter}`).toUpperCase();

export class Settings {
  readonly #initial: Readonly<SettingValues>;
  readonly #clock: Clock;
  /** Only a version that was asked for shows in the answers of the server. */
  readonly #hasOwnVersion: boolean;
  values: Readonly<SettingValues>;

  constructor(clock: Clock, environment: Readonly<Record<string, string | undefined>> = {}) {
    const given = Object.entries(DEFAULTS).flatMap(([name, value]) => {
      const text = environment[variableOf(name)];
      if (text === undefined) return [];
      return [[name, typeof value === "number" ? Number(text) : typeof value === "boolean" ? text === "true" : text]];
    });
    this.#clock = clock;
    this.values = DEFAULTS;
    this.#hasOwnVersion = environment[variableOf("version")] !== undefined;
    const problem = this.change(Object.fromEntries(given));
    if (problem) throw new Error(problem);
    this.#initial = this.values;
  }

  get rules(): Rules {
    return VERSIONS[this.values.version];
  }

  get reportedVersion(): string | undefined {
    return this.#hasOwnVersion || this.values.version !== DEFAULTS.version ? this.rules.version : undefined;
  }

  /** Returns what is wrong, if something is. Nothing changes then. */
  change(changes: unknown): string | null {
    if (typeof changes !== "object" || changes === null || Array.isArray(changes)) return "An object with settings is needed.";
    for (const [name, value] of Object.entries(changes)) {
      const current: unknown = Object.hasOwn(DEFAULTS, name) ? DEFAULTS[name as keyof SettingValues] : undefined;
      if (current === undefined) return `There is no setting ${name}.`;
      if (typeof value !== typeof current || (typeof value === "number" && !Number.isFinite(value))) return `${name} has to be a ${typeof current}.`;
      if (typeof value === "number" && value < 0 && name !== "clockShiftMs") return `${name} must not be negative.`;
      if (name === "version" && !Object.hasOwn(VERSIONS, value as string)) return `version has to be one of ${Object.keys(VERSIONS).join(", ")}.`;
    }
    this.values = { ...this.values, ...changes };
    this.#clock.shiftMs = this.values.clockShiftMs;
    return null;
  }

  reset(): void {
    this.change(this.#initial);
  }
}
