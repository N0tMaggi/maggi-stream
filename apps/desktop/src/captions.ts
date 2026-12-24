import { captionTrack, spokenLanguage, type CaptionLanguage, type PlaybackSource } from "@maggi-stream/core";
import { Channel, invoke } from "@tauri-apps/api/core";
import { CaptionModelError, type CaptionModel, type CaptionModelProblem } from "../../web/src/platform/platform.ts";
import { call } from "./ipc.ts";
import { positionInFile } from "./source.ts";

/** Matches `CaptionFilm` in `src-tauri/src/captions/mod.rs`. */
export interface CaptionFilm {
  itemId: string;
  versionId: string;
  audio: number | null;
  center: boolean;
  spoken: CaptionLanguage | null;
  language: CaptionLanguage;
  durationSeconds: number;
}

/** From 5.0 on, every layout has a center channel. */
const CHANNELS_WITH_CENTER = 5;

export function toCaptionFilm(source: PlaybackSource, language: CaptionLanguage): CaptionFilm | null {
  const track = captionTrack(source);
  const spoken = track && spokenLanguage(track);
  if (!track || spoken === "other") return null;
  return {
    itemId: source.itemId,
    versionId: source.versionId,
    audio: positionInFile(source.version.audio, track.index),
    center: (track.channels ?? 0) >= CHANNELS_WITH_CENTER,
    spoken,
    language,
    durationSeconds: source.durationSeconds ?? 0,
  };
}

/** The codes in `src-tauri/src/error.rs`. */
const PROBLEMS: Readonly<Record<string, CaptionModelProblem>> = {
  "captions-download": "download",
  "captions-damaged": "damaged",
  "captions-disk": "disk",
};

async function step(command: string, args?: Record<string, unknown>): Promise<void> {
  try {
    await invoke(command, args);
  } catch (error) {
    const { code } = (typeof error === "object" && error !== null ? error : {}) as { code?: unknown };
    throw new CaptionModelError(PROBLEMS[String(code)] ?? "download");
  }
}

interface ModelState {
  installed: boolean;
  bytes: number;
}

const modelState = () => call<ModelState | null>("caption_model");

/** `null` where the app cannot make subtitles itself. */
export async function loadCaptionModel(): Promise<CaptionModel | null> {
  const state = await modelState().catch(() => null);
  return state && {
    bytes: state.bytes,
    isInstalled: async () => (await modelState())?.installed ?? false,
    download: (onPercent) => step("download_caption_model", { percent: new Channel<number>(onPercent) }),
    cancel: () => call("cancel_caption_model"),
    remove: () => step("remove_caption_model"),
  };
}
