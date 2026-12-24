import { spawn } from "node:child_process";
import { existsSync, statSync } from "node:fs";
import { mkdir, rename, rm } from "node:fs/promises";
import { join } from "node:path";
import { clipCommand, hlsCommand } from "./clips.ts";
import type { Clip, SegmentContainer } from "./clips.ts";

const MAX_HLS_BITRATE = 8_000_000;
const MIN_HLS_BITRATE = 150_000;

function ffmpeg(args: string[], cwd: string): Promise<void> {
  return new Promise((resolve, reject) => {
    const process = spawn("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y", ...args], { cwd, stdio: ["ignore", "ignore", "inherit"] });
    process.on("error", (cause) => reject(new Error("ffmpeg is needed on the PATH to create the test clips.", { cause })));
    process.on("exit", (code) => (code === 0 ? resolve() : reject(new Error(`ffmpeg failed with code ${code}.`))));
  });
}

/** Creates clips and HLS renditions once and keeps them in the media folder. */
export class MediaStore {
  readonly #root: string;
  readonly #pending = new Map<string, Promise<void>>();

  constructor(root: string) {
    this.#root = root;
  }

  path(clip: Clip): string {
    return join(this.#root, clip.file);
  }

  size(clip: Clip): number {
    return statSync(this.path(clip)).size;
  }

  async prepare(clips: Clip[]): Promise<void> {
    await mkdir(this.#root, { recursive: true });
    await Promise.all(clips.filter((clip) => !existsSync(this.path(clip))).map(async (clip) => {
      console.log(`Creating ${clip.file} ...`);
      // The extension has to stay last, ffmpeg picks the container by it.
      const partial = join(this.#root, `partial-${clip.file}`);
      await ffmpeg(clipCommand(clip, partial), this.#root);
      await rename(partial, this.path(clip));
    }));
  }

  /** Returns the folder of a rendition, converting it on first use. */
  async hls(clip: Clip, audioOrdinal: number, requestedBitrate: number, container: SegmentContainer): Promise<string> {
    const original = (this.size(clip) * 8) / clip.seconds;
    const limit = Math.min(requestedBitrate || MAX_HLS_BITRATE, original * 2, MAX_HLS_BITRATE);
    const bitrate = Math.round(Math.max(limit, MIN_HLS_BITRATE));
    const name = `${clip.file}-a${audioOrdinal}-${bitrate}-${container}`;
    const folder = join(this.#root, "hls", name);
    if (!existsSync(folder)) {
      const running = this.#pending.get(name) ?? this.#convert(clip, audioOrdinal, bitrate, container, folder).finally(() => this.#pending.delete(name));
      this.#pending.set(name, running);
      await running;
    }
    return folder;
  }

  async #convert(clip: Clip, audioOrdinal: number, bitrate: number, container: SegmentContainer, folder: string): Promise<void> {
    const partial = `${folder}.partial`;
    await rm(partial, { recursive: true, force: true });
    await mkdir(partial, { recursive: true });
    await ffmpeg(hlsCommand(clip, this.path(clip), audioOrdinal, bitrate, container), partial);
    await rename(partial, folder);
  }
}
