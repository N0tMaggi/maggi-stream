/** Makes all clips in advance, for computers whose ffmpeg cannot encode them. */

import { join } from "node:path";
import { CLIPS } from "./clips.ts";
import { MediaStore } from "./media-store.ts";

/** What the tests of the apps ask for. */
const BITRATES = [1_000_000, 2_000_000];

const media = new MediaStore(join(import.meta.dirname, "..", "media"));
const clips = Object.values(CLIPS);
await media.prepare(clips);
for (const clip of clips) {
  for (const bitrate of BITRATES) await media.hls(clip, 0, bitrate, "ts");
}
