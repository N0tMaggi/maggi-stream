/**
 * Uses the built app for Linux like a person would and saves what the screen shows.
 *
 *   node tools/try-linux.ts <app> <folder for the pictures> [pid of a compositor to stop half way]
 *
 * Needs an X server with a window manager, mpv, WebKitWebDriver, xdotool, ImageMagick
 * and a running tools/mock-jellyfin. See .github/workflows/linux.yml. With TEXT_DPI it
 * checks that the page follows the text size of the desktop.
 */

import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const [app = "", folder = "shots", compositor] = process.argv.slice(2);
const SERVER = `http://127.0.0.1:${process.env["MOCK_JELLYFIN_PORT"] ?? 8097}`;
const DRIVER_PORT = 4567;
const DRIVER = `http://127.0.0.1:${DRIVER_PORT}`;

interface Box { x: number; y: number; width: number; height: number }

const run = (program: string, ...args: string[]): string =>
  execFileSync(program, args, { encoding: "utf8", timeout: 20_000 }).trim();
const failures: string[] = [];

function check(what: string, passed: boolean, detail = ""): void {
  console.log(`${passed ? "ok    " : "FAILED"} ${what}${detail && ` (${detail})`}`);
  if (!passed) failures.push(what);
}

async function until(what: string, condition: () => Promise<boolean> | boolean, seconds = 20): Promise<void> {
  const end = Date.now() + seconds * 1000;
  while (Date.now() < end) {
    if (await condition()) return;
    await sleep(200);
  }
  shot("timeout");
  throw new Error(`Waited in vain: ${what}`);
}

// --- Screen ---

mkdirSync(folder, { recursive: true });
let shots = 0;

function shot(name: string): string {
  const file = join(folder, `${String(++shots).padStart(2, "0")}-${name}.png`);
  run("import", "-window", "root", file);
  return file;
}

const crop = ({ x, y, width, height }: Box) => ["-crop", `${width}x${height}+${x}+${y}`, "+repage"];

/** 0 for a plain area. */
const detail = (file: string, box: Box): number =>
  Number(run("convert", file, ...crop(box), "-colorspace", "Gray", "-format", "%[fx:standard_deviation]", "info:"));

const color = (file: string, x: number, y: number): string =>
  run("convert", file, "-crop", `1x1+${x}+${y}`, "-depth", "8", "-format", "%[hex:p{0,0}]", "info:").slice(0, 6);

const content = (file: string, box: Box): string => run("convert", file, ...crop(box), "-format", "%#", "info:");

/**
 * The film has a picture and it moves. Without a graphics card a frame can take
 * seconds with the custom engine, that is slow but not broken.
 */
async function checkVideo(what: string, name: string): Promise<string> {
  const { x, y, width, height } = windowBox();
  // Left of the picture settings, between the bars.
  const middle = { x, y: y + 150, width: Math.round(width * 0.6), height: height - 300 };
  const first = shot(name);
  check(`${what}: the film shows`, detail(first, middle) > 0.05, `detail ${detail(first, middle)}`);
  const before = content(first, middle);
  const start = Date.now();
  let moved = false;
  while (!moved && Date.now() - start < 15_000) {
    await sleep(300);
    const next = join(folder, "next.png");
    run("import", "-window", "root", next);
    moved = content(next, middle) !== before;
  }
  check(`${what}: the film moves`, moved, `after ${((Date.now() - start) / 1000).toFixed(1)} s`);
  return first;
}

// --- Window ---

const windowId = (): string => run("xdotool", "search", "--onlyvisible", "--class", "maggi-stream").split("\n").at(-1) ?? "";

function windowBox(): Box {
  const values = Object.fromEntries(
    run("xdotool", "getwindowgeometry", "--shell", windowId()).split("\n").map((line) => line.split("=")),
  ) as Record<string, string>;
  return { x: Number(values["X"]), y: Number(values["Y"]), width: Number(values["WIDTH"]), height: Number(values["HEIGHT"]) };
}

const hasState = (state: string): boolean => run("xprop", "-id", windowId(), "_NET_WM_STATE").includes(state);
const describe = ({ x, y, width, height }: Box): string => `${width}x${height}+${x}+${y}`;
const key = (name: string): string => run("xdotool", "key", name);

/** With the real pointer, unlike the click of WebDriver. */
async function click(selector: string, times = 1): Promise<void> {
  // As parts of the page, because WebKit enlarges it when the desktop asks for larger text.
  const inside = await script<{ x: number; y: number }>(
    "const e = document.querySelector(arguments[0]); e.scrollIntoView({ block: 'nearest' }); const r = e.getBoundingClientRect(); return { x: (r.x + r.width / 2) / innerWidth, y: (r.y + r.height / 2) / innerHeight };",
    selector,
  );
  const { x, y, width, height } = windowBox();
  run("xdotool", "mousemove", String(Math.round(x + inside.x * width)), String(Math.round(y + inside.y * height)));
  // Also gives the player the time to bring back its controls.
  await sleep(500);
  run("xdotool", "click", "--repeat", String(times), "--delay", "80", "1");
}

// --- Page ---

let session = "";

async function driver<T>(method: string, path: string, body?: unknown): Promise<T> {
  const answer = await fetch(`${DRIVER}${path}`, {
    method,
    signal: AbortSignal.timeout(30_000),
    ...(body === undefined ? {} : { headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) }),
  });
  const { value } = (await answer.json()) as { value: T & { error?: string; message?: string } };
  if (!answer.ok) throw new Error(`${path}: ${value.error} ${value.message}`);
  return value;
}

const script = <T>(text: string, ...args: unknown[]): Promise<T> =>
  driver("POST", `/session/${session}/execute/sync`, { script: text, args });

const exists = (selector: string): Promise<boolean> => script("return document.querySelector(arguments[0]) !== null;", selector);

async function type(selector: string, text: string): Promise<void> {
  const element = await driver<Record<string, string>>("POST", `/session/${session}/element`, { using: "css selector", value: selector });
  await driver("POST", `/session/${session}/element/${Object.values(element)[0]}/value`, { text });
}

const mpvRuns = (): boolean => {
  try {
    return run("pgrep", "-f", "input-ipc-client") !== "";
  } catch {
    return false;
  }
};

async function start(): Promise<void> {
  const { sessionId } = await driver<{ sessionId: string }>("POST", "/session", {
    capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary: resolve(app), args: [] } } },
  });
  session = sessionId;
  await until("the first page", () => exists("input, a[href^='/item/']"));
  await until("the window", () => windowId() !== "");
}

async function openPlayer(title: string): Promise<void> {
  // The rows of the start page arrive one after the other.
  await until(`a link to ${title}`, () => script(
    "const link = [...document.querySelectorAll(\"a[href^='/item/']\")].find((a) => a.textContent.includes(arguments[0]) || a.getAttribute('aria-label')?.includes(arguments[0])); link?.click(); return link !== undefined;",
    title,
  ));
  // The start page has links to play, too.
  await until("the page of the film", () => script("return location.pathname.startsWith('/item/') && document.querySelector(\"a[href^='/play/']\") !== null;"));
  await sleep(500);
  await click("a[href^='/play/']");
}

async function play(title: string): Promise<void> {
  await openPlayer(title);
  await until("the player", () => exists("[data-testid='video-area']"));
  await until("mpv", mpvRuns);
  await sleep(6000);
}

// --- What a person does ---

async function signIn(): Promise<void> {
  shot("sign-in");
  await type("input[inputmode='url']", SERVER);
  await click("form button[type='submit']");
  await until("the connection", () => script("return document.querySelector(\"form button[type='submit']\").disabled;"));
  await type("input[name='username']", "demo");
  await type("input[name='password']", "demo");
  key("Return");
  await until("the start page", () => exists("a[href^='/item/']"));
  await until("pictures", () => script("return [...document.images].filter((i) => i.src.startsWith('media:') && i.naturalWidth > 0).length > 3;"));
  await sleep(3000);
  shot("home");
  const zoom = windowBox().width / (await script<number>("return innerWidth;"));
  const wanted = Number(process.env["TEXT_DPI"] ?? 0) / 96 || zoom;
  check("the page has the text size of the desktop", Math.abs(zoom - wanted) < 0.02, `${zoom.toFixed(2)} times`);
}

const choosePreset = (name: string): Promise<void> =>
  script("[...document.querySelectorAll('[aria-pressed]')].find((b) => b.textContent === arguments[0]).click();", name);

async function watch(): Promise<void> {
  await play("Harbour Nine");
  // Brings the controls back.
  run("xdotool", "mousemove_relative", "--", "-40", "-60");
  await sleep(500);
  const file = await checkVideo("in a window", "player");
  const { x, y, width, height } = windowBox();
  check("the controls lie above the film", detail(file, { x, y: y + height - 90, width, height: 80 }) > 0.02);

  key("p");
  await until("the picture settings", () => exists("[aria-pressed]"));
  await choosePreset("Sharp");
  key("i");
  await sleep(2500);
  await checkVideo("custom engine", "custom-engine");
  console.log(await script<string>("return document.querySelector('main').innerText.replaceAll('\\n', ' | ');"));
  key("v");
  await sleep(1500);
  await checkVideo("compare", "compare");
  key("v");
  key("i");
  await choosePreset("Original");
  key("p");
  await sleep(3000);
}

const seconds = (): Promise<number> =>
  script("const [, m, s] = /(\\d+):(\\d+) \\/ /.exec(document.querySelector('main').innerText); return m * 60 + Number(s);");

/** The server converts to stay below a limit, and the film goes on where it was. */
async function convert(): Promise<void> {
  const before = await seconds();
  await click("[aria-label='Quality and speed']");
  await until("the menu", () => exists("[role='menuitemradio']"));
  await script("[...document.querySelectorAll('[role=menuitemradio]')].find((e) => /\\s1\\sMbps$/.test(e.textContent)).id = 'limit';");
  await sleep(500);
  await click("#limit");
  key("i");
  await until("the conversion", () => script("return document.body.innerText.includes('Converted by server');"), 40);
  await sleep(4000);
  await checkVideo("converted film", "converted");
  const now = await seconds();
  check("it goes on at the same place", now >= before && now < before + 25, `${before} s to ${now} s`);
  key("Left");
  await sleep(2000);
  await checkVideo("after a jump in the converted film", "converted-jump");
  const back = await seconds();
  check("the jump leads back", back < now + 5 && back > 0, `${now} s to ${back} s`);
  key("i");
}

async function moveWindow(): Promise<void> {
  run("xdotool", "windowsize", windowId(), "1000", "620");
  await sleep(1500);
  check("the window has the new size", windowBox().width === 1000, describe(windowBox()));
  await checkVideo("smaller window", "resized");

  const at = windowBox();
  run("xdotool", "mousemove", String(at.x + 500), String(at.y + 25));
  await sleep(300);
  run("xdotool", "mousedown", "1");
  await sleep(500);
  for (let step = 0; step < 10; step++) {
    run("xdotool", "mousemove_relative", "--", "8", "6");
    await sleep(30);
  }
  run("xdotool", "mouseup", "1");
  await sleep(500);
  check("dragging the title bar moves the window", windowBox().x !== at.x, `${describe(at)} to ${describe(windowBox())}`);

  const edge = windowBox();
  run("xdotool", "mousemove", String(edge.x + edge.width - 2), String(edge.y + 300));
  await sleep(300);
  run("xdotool", "mousedown", "1");
  await sleep(300);
  run("xdotool", "mousemove_relative", "--", "60", "0");
  await sleep(300);
  run("xdotool", "mouseup", "1");
  await sleep(500);
  check("dragging the edge resizes the window", windowBox().width > edge.width, describe(windowBox()));

  const title = windowBox();
  run("xdotool", "mousemove", String(title.x + 500), String(title.y + 25));
  await sleep(200);
  run("xdotool", "click", "--repeat", "2", "--delay", "80", "1");
  await sleep(1500);
  check("a double click maximises", hasState("MAXIMIZED") && windowBox().width > title.width, describe(windowBox()));
  check("the button offers to restore", await exists("[aria-label='Restore']"));
  await checkVideo("maximised", "maximised");
  await click(".window-controls button:nth-child(2)");
  await sleep(1000);
  check("the button restores", windowBox().width < 1200, describe(windowBox()));
}

/** The film is short and must not end during a check. */
function rewind(): void {
  for (let i = 0; i < 4; i++) key("j");
}

async function fullscreen(): Promise<void> {
  rewind();
  key("f");
  await sleep(1500);
  const [width, height] = run("xdotool", "getdisplaygeometry").split(" ").map(Number);
  const box = windowBox();
  check("the window manager knows about full screen", hasState("FULLSCREEN"));
  check("full screen covers the screen", box.width === width && box.height === height, describe(box));
  await sleep(3500);
  await checkVideo("full screen", "full-screen");
  key("Escape");
  await sleep(1000);
  check("Escape leaves full screen", !hasState("FULLSCREEN") && windowBox().width < box.width, describe(windowBox()));
}

async function minimise(): Promise<void> {
  const id = windowId();
  rewind();
  await click(".window-controls button:first-child");
  await sleep(1500);
  check("the button minimises", run("xprop", "-id", id, "WM_STATE").includes("Iconic"));
  run("xdotool", "windowmap", id, "windowactivate", id);
  await sleep(1500);
  await checkVideo("after minimising", "restored");
}

async function leavePlayer(): Promise<void> {
  await script("history.back();");
  await until("mpv to end", () => !mpvRuns());
  await sleep(1000);
  const { x, y, width, height } = windowBox();
  const file = shot("after-the-film");
  check("the page is opaque again", color(file, x + width - 6, y + height - 6) === "0D0D0D", color(file, x + width - 6, y + height - 6));
}

async function crash(): Promise<void> {
  await script("document.querySelector(\"a[href='/']\").click();");
  await until("the start page", () => exists("a[href^='/item/']"));
  await sleep(500);
  await play("Harbour Nine");
  run("kill", "-KILL", run("xdotool", "getwindowpid", windowId()));
  await until("mpv to end after a crash", () => !mpvRuns(), 5);
  check("mpv ends with a crashed app", true);
}

/** Also shows that the sign-in has been stored. */
async function withoutMpv(): Promise<void> {
  webDriver.kill();
  await sleep(1000);
  webDriver = startDriver({ MAGGI_MPV: "/nonexistent" });
  await sleep(1000);
  await start();
  await until("the start page", () => exists("a[href^='/item/']"));
  await openPlayer("Harbour Nine");
  await until("the message", () => script("return document.body.innerText.includes('Install the package');"));
  shot("without-mpv");
  check("a missing mpv gives a message", true);
}

const startDriver = (extra: Record<string, string> = {}) =>
  spawn("WebKitWebDriver", [`--port=${DRIVER_PORT}`], {
    stdio: ["ignore", "inherit", "inherit"],
    env: { ...process.env, TAURI_WEBVIEW_AUTOMATION: "true", ...extra },
  });

let webDriver = startDriver();
try {
  await sleep(1000);
  await start();
  await signIn();
  await watch();
  await convert();
  await moveWindow();
  await fullscreen();
  await minimise();
  if (compositor) {
    run("kill", compositor);
    await sleep(1000);
    await checkVideo("without a compositor", "no-compositor");
  }
  await leavePlayer();
  await crash();
  await withoutMpv();
} catch (error) {
  failures.push(String(error));
  shot("failed");
} finally {
  webDriver.kill();
  rmSync(join(folder, "next.png"), { force: true });
}
if (failures.length > 0) {
  console.error(`\n${failures.length} problems:\n${failures.join("\n")}`);
}
process.exit(failures.length > 0 ? 1 : 0);
