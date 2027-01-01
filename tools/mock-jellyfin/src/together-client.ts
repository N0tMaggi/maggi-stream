/**
 * Somebody else to watch with, for tests of the apps. Needs no player, the film is simulated.
 *   node tools/mock-jellyfin/src/together-client.ts --create Evening --film "Night Freight"
 *   node tools/mock-jellyfin/src/together-client.ts --user guest --join Evening --load 3
 * Prints one JSON object per line. Reads commands from standard input: play, pause, seek 30, next,
 * previous, open <title> [at <seconds>], leave, quit.
 */
import { createInterface } from "node:readline";
import { parseArgs } from "node:util";
import { toIso } from "./clock.ts";
import { randomDevice, Viewer } from "./viewer.ts";

const USAGE = `Usage: node together-client.ts [options]
  --server <url>        http://127.0.0.1:8097
  --user <name>         demo
  --password <text>     like the name
  --device <name>       a random one, every device is a member of its own
  --create <group>      creates a group
  --join <group>        joins by name or id, waits until it exists. Without both: the first group
  --film <title or id>  opens a title for the group
  --start <seconds>     where it starts
  --load <seconds>      how long a title takes to load (0.2)
  --jump <seconds>      how long a jump takes (0.1)
  --stall-at <seconds>  runs out of data once at this position
  --stall-for <seconds> for this long (3)
  --clock-off <seconds> how far the own clock is ahead, --clock-off=-5 if it is behind
  --every <seconds>     how often to print the position (1)
  --for <seconds>       leaves after this time`;

const LOOK_AGAIN_MS = 500;

const text = { type: "string" } as const;
const { values } = (() => {
  try {
    return parseArgs({
      options: {
        server: text, user: text, password: text, device: text, create: text, join: text, film: text, start: text, load: text, jump: text,
        "stall-at": text, "stall-for": text, "clock-off": text, every: text, for: text, help: { type: "boolean" },
      },
    });
  } catch (error) {
    console.error(`${error instanceof Error ? error.message : String(error)}\n\n${USAGE}`);
    process.exit(2);
  }
})();
if (values.help) {
  console.log(USAGE);
  process.exit(0);
}

const given = (name: "start" | "load" | "jump" | "stall-at" | "stall-for" | "clock-off" | "every" | "for"): number | undefined => {
  const value = values[name];
  if (value === undefined) return undefined;
  const number = Number(value);
  if (value.trim() !== "" && Number.isFinite(number)) return number;
  console.error(`--${name} has to be a number.\n\n${USAGE}`);
  process.exit(2);
};
const whenGiven = <Name extends string>(name: Name, value: number | undefined) =>
  (value === undefined ? {} : { [name]: value }) as { [key in Name]?: number };

const user = values.user ?? "demo";
const device = values.device ?? randomDevice();
const every = given("every") ?? 1;
const duration = given("for");

/** The time is that of the server as this viewer knows it, so that the lines of several viewers can be compared. */
function print(event: string, details: Record<string, unknown> = {}): void {
  const { position } = viewer;
  console.log(JSON.stringify({
    at: toIso(viewer.serverTime), device, event, ...details,
    ...(position && { position: position.seconds, playing: position.isPlaying, offBy: position.offBySeconds, title: position.title }),
  }));
}

const viewer: Viewer = new Viewer({
  server: values.server ?? "http://127.0.0.1:8097", user, password: values.password ?? user, device, onEvent: print,
  ...whenGiven("loadSeconds", given("load")), ...whenGiven("seekSeconds", given("jump")), ...whenGiven("stallAtSeconds", given("stall-at")),
  ...whenGiven("stallSeconds", given("stall-for")), ...whenGiven("clockOffSeconds", given("clock-off")),
});

async function quit(code = 0): Promise<void> {
  await viewer.stop();
  process.exit(code);
}

async function joinGroup(wanted: string | undefined): Promise<void> {
  for (;;) {
    const group = (await viewer.groups()).find(({ GroupId, GroupName }) => !wanted || GroupName === wanted || GroupId === wanted.replaceAll("-", ""));
    if (group) return viewer.join(group.GroupId);
    await new Promise((resolve) => setTimeout(resolve, LOOK_AGAIN_MS));
  }
}

async function obey(line: string): Promise<void> {
  const [command = "", ...rest] = line.trim().split(/\s+/);
  const argument = rest.join(" ");
  switch (command) {
    case "": return;
    case "play": return viewer.play();
    case "pause": return viewer.pause();
    case "next": return viewer.next();
    case "previous": return viewer.previous();
    case "leave": return viewer.leave();
    case "quit": return quit();
    case "seek": {
      if (argument === "" || !Number.isFinite(Number(argument))) throw new Error("seek needs a number of seconds.");
      return viewer.seek(Number(argument));
    }
    case "open": {
      const [, title = argument, start = "0"] = /^(.*) at ([\d.]+)$/.exec(argument) ?? [];
      return viewer.open(title, Number(start));
    }
    default: throw new Error(`There is no command ${command}.`);
  }
}

process.on("SIGINT", () => void quit());
try {
  await viewer.start();
  if (values.create !== undefined) await viewer.create(values.create);
  else await joinGroup(values.join);
  if (values.film !== undefined) await viewer.open(values.film, given("start"));
} catch (error) {
  print("problem", { message: error instanceof Error ? error.message : String(error) });
  await quit(1);
}

setInterval(() => viewer.position && print("position"), every * 1000);
if (duration !== undefined) setTimeout(() => void quit(), duration * 1000);
// The end of the input does not end the viewer, so it can run without one.
createInterface({ input: process.stdin }).on("line", (line) => {
  obey(line).catch((error: unknown) => print("problem", { message: error instanceof Error ? error.message : String(error) }));
});
