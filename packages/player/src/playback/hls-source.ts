import type Hls from "hls.js";
import type { ErrorData } from "hls.js";
import { RetryBudget } from "../retry-budget.ts";
import type { AttachContext } from "./attachment.ts";
import { attachFile } from "./file-source.ts";

const RETRIES = 4;
const RETRY_WINDOW_MS = 60_000;
const RETRY_DELAY_MS = 1000;
const MEGABYTE = 1024 * 1024;

const describe = ({ response, details }: ErrorData): string => {
  if (details === "manifestParsingError") return "The server did not send a valid stream.";
  if (response?.code === 401 || response?.code === 403) return "You are signed out or not allowed to play this.";
  if (response?.code === 404) return "The stream does not exist any more.";
  return "The connection to the server was lost.";
};

/** Plays HLS with hls.js, or natively where Media Source Extensions are missing. */
export async function attachHls(context: AttachContext): Promise<void> {
  const { video, source, signal, resumeAt, onFatal } = context;
  const { default: HlsPlayer } = await import("hls.js");
  if (signal.aborted) return;
  if (!HlsPlayer.isSupported()) {
    if (video.canPlayType("application/vnd.apple.mpegurl")) attachFile(context);
    else onFatal("This browser cannot play HLS streams.");
    return;
  }

  const hls = new HlsPlayer({
    startPosition: resumeAt(),
    maxBufferLength: 30,
    maxMaxBufferLength: 120,
    maxBufferSize: 60 * MEGABYTE,
    backBufferLength: 30,
    // Subtitles come as a separate file and are drawn by the player.
    renderTextTracksNatively: false,
    enableWebVTT: false,
    enableCEA708Captions: false,
  });
  signal.addEventListener("abort", () => hls.destroy(), { once: true });
  recover(hls, HlsPlayer, signal, onFatal);

  await new Promise<void>((resolve) => {
    signal.addEventListener("abort", () => resolve(), { once: true });
    hls.once(HlsPlayer.Events.MEDIA_ATTACHED, () => resolve());
    hls.attachMedia(video);
    hls.loadSource(source.url);
  });
}

function recover(hls: Hls, HlsPlayer: typeof Hls, signal: AbortSignal, onFatal: (message: string) => void): void {
  const network = new RetryBudget(RETRIES, RETRY_WINDOW_MS);
  const media = new RetryBudget(2, RETRY_WINDOW_MS);
  let manifestLoaded = false;
  hls.on(HlsPlayer.Events.MANIFEST_PARSED, () => { manifestLoaded = true; });

  hls.on(HlsPlayer.Events.ERROR, (_, data) => {
    if (!data.fatal || signal.aborted) return;
    if (data.type === HlsPlayer.ErrorTypes.MEDIA_ERROR) {
      const attempt = media.take();
      if (attempt === null) {
        onFatal("The video could not be decoded.");
        return;
      }
      if (attempt > 1) hls.swapAudioCodec();
      hls.recoverMediaError();
      return;
    }
    const code = data.response?.code ?? 0;
    const permanent = (code >= 400 && code < 500)
      || data.details === HlsPlayer.ErrorDetails.MANIFEST_PARSING_ERROR;
    const attempt = data.type === HlsPlayer.ErrorTypes.NETWORK_ERROR && !permanent ? network.take() : null;
    if (attempt === null) {
      onFatal(describe(data));
      return;
    }
    const timer = setTimeout(() => {
      if (manifestLoaded) hls.startLoad();
      else if (hls.url) hls.loadSource(hls.url);
    }, RETRY_DELAY_MS * attempt);
    signal.addEventListener("abort", () => clearTimeout(timer), { once: true });
  });
}
