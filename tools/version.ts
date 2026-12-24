/**
 * Keeps the version of all apps in step.
 *   node tools/version.ts set 1.2.3
 *   node tools/version.ts check v1.2.3
 */
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const ROOT = join(import.meta.dirname, "..");
const VERSION = /^\d+\.\d+\.\d+$/;

/** The first match in each file is the version of the product. */
const PLACES = [
  { file: "package.json", pattern: /("version": ")([^"]+)/ },
  { file: "Cargo.toml", pattern: /(\[workspace\.package\]\nversion = ")([^"]+)/ },
  { file: "apps/desktop/src-tauri/tauri.conf.json", pattern: /("version": ")([^"]+)/ },
  { file: "packaging/arch/maggi-stream/PKGBUILD", pattern: /(\npkgver=)(.+)/ },
  { file: "packaging/arch/maggi-stream-lite/PKGBUILD", pattern: /(\npkgver=)(.+)/ },
];

const [command, argument = ""] = process.argv.slice(2);
const version = argument.replace(/^v/, "");
if (!VERSION.test(version) || (command !== "set" && command !== "check")) {
  console.error("Usage: node tools/version.ts <set|check> <major.minor.patch>");
  process.exit(2);
}

for (const { file, pattern } of PLACES) {
  const path = join(ROOT, file);
  const text = readFileSync(path, "utf8").replaceAll("\r\n", "\n");
  const current = pattern.exec(text)?.[2];
  if (current === undefined) throw new Error(`No version found in ${file}`);
  if (command === "set") writeFileSync(path, text.replace(pattern, `$1${version}`));
  else if (current !== version) {
    console.error(`${file} has version ${current}, expected ${version}`);
    process.exitCode = 1;
  }
}
