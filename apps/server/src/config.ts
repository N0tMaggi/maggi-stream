import { isIP } from "node:net";
import { fileURLToPath } from "node:url";

export interface Config {
  jellyfinUrl: URL;
  sessionSecret: string;
  sessionSeconds: number;
  host: string;
  port: number;
  /** Reverse proxies in front of the app, whose `X-Forwarded-For` entries can be believed. */
  trustedProxies: number;
  webRoot: string;
  /** Allows the session cookie over plain http. Local development only. */
  insecureCookie: boolean;
}

export class ConfigError extends Error {
  constructor(problems: readonly string[]) {
    super(`Invalid configuration:\n${problems.map((problem) => `  - ${problem}`).join("\n")}`);
    this.name = "ConfigError";
  }
}

type Environment = Readonly<Record<string, string | undefined>>;

const MIN_SECRET_LENGTH = 32;
const SECONDS_PER_DAY = 86_400;
const DEFAULT_WEB_ROOT = fileURLToPath(new URL("../../web/dist", import.meta.url));

const isLoopback = (host: string): boolean =>
  host === "localhost" || host === "::1" || (isIP(host) === 4 && host.startsWith("127."));

/** Reads and checks the environment. Reports every problem at once. */
export function loadConfig(env: Environment): Config {
  const problems: string[] = [];

  const integer = (name: string, fallback: number, min: number, max: number): number => {
    const raw = env[name]?.trim();
    if (!raw) return fallback;
    const value = Number(raw);
    if (/^\d+$/.test(raw) && value >= min && value <= max) return value;
    problems.push(`${name} must be a whole number from ${min} to ${max}.`);
    return fallback;
  };
  const flag = (name: string): boolean => {
    const raw = env[name]?.trim() || "0";
    if (raw !== "0" && raw !== "1") problems.push(`${name} must be 0 or 1.`);
    return raw === "1";
  };

  const jellyfinUrl = parseJellyfinUrl(env["JELLYFIN_URL"], problems);
  const sessionSecret = env["SESSION_SECRET"]?.trim() ?? "";
  if (sessionSecret.length < MIN_SECRET_LENGTH) {
    problems.push(`SESSION_SECRET must have at least ${MIN_SECRET_LENGTH} characters. Generate one with: openssl rand -hex 32`);
  }

  const host = env["HOST"]?.trim() || "127.0.0.1";
  const insecureCookie = flag("DEV_INSECURE_COOKIE");
  if (insecureCookie && !isLoopback(host)) {
    problems.push("DEV_INSECURE_COOKIE is for local development and needs HOST to be a loopback address such as 127.0.0.1.");
  }

  const config: Config = {
    jellyfinUrl,
    sessionSecret,
    sessionSeconds: integer("SESSION_DAYS", 30, 1, 365) * SECONDS_PER_DAY,
    host,
    port: integer("PORT", 3080, 1, 65_535),
    trustedProxies: integer("TRUSTED_PROXIES", 0, 0, 10),
    webRoot: env["WEB_ROOT"]?.trim() || DEFAULT_WEB_ROOT,
    insecureCookie,
  };
  if (problems.length > 0) throw new ConfigError(problems);
  return config;
}

function parseJellyfinUrl(raw: string | undefined, problems: string[]): URL {
  const placeholder = new URL("http://invalid.invalid");
  if (!raw?.trim()) {
    problems.push("JELLYFIN_URL is missing, for example http://127.0.0.1:8096");
    return placeholder;
  }
  const url = URL.parse(raw.trim());
  if (!url || (url.protocol !== "http:" && url.protocol !== "https:")) {
    problems.push("JELLYFIN_URL must be an http or https address, for example http://127.0.0.1:8096");
    return placeholder;
  }
  if (url.username || url.password || url.search || url.hash) {
    problems.push("JELLYFIN_URL must not contain credentials, a query or a fragment.");
  }
  return url;
}
