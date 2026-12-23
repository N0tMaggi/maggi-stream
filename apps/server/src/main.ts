import { createApp } from "./app.ts";
import { ConfigError, loadConfig } from "./config.ts";
import { consoleLog as log } from "./log.ts";
import { StaticFiles } from "./static-files.ts";

const SHUTDOWN_GRACE_MS = 10_000;

function readConfig() {
  try {
    return loadConfig(process.env);
  } catch (error) {
    if (!(error instanceof ConfigError)) throw error;
    console.error(error.message);
    process.exit(1);
  }
}

const config = readConfig();
const staticFiles = await StaticFiles.load(config.webRoot);
if (staticFiles.isEmpty) log("warn", "web build not found, only the API is available", { webRoot: config.webRoot });
if (config.insecureCookie) log("warn", "DEV_INSECURE_COOKIE is on, never use this on a public server");

const server = createApp({ config, staticFiles, log });
server.on("error", (error) => {
  log("error", "server failed", { reason: error.message });
  process.exit(1);
});
server.listen(config.port, config.host, () => log("info", "listening", { host: config.host, port: config.port }));

function shutdown(signal: NodeJS.Signals): void {
  log("info", "shutting down", { signal });
  server.close(() => process.exit(0));
  server.closeIdleConnections();
  // Running video streams would keep the process alive for hours.
  setTimeout(() => server.closeAllConnections(), SHUTDOWN_GRACE_MS).unref();
}
process.once("SIGTERM", shutdown);
process.once("SIGINT", shutdown);
