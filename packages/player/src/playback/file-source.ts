import { RetryBudget } from "../retry-budget.ts";
import type { AttachContext } from "./attachment.ts";

const RETRIES = 3;
const RETRY_WINDOW_MS = 60_000;
const RETRY_DELAY_MS = 800;

const MESSAGES: Record<number, string> = {
  [MediaError.MEDIA_ERR_NETWORK]: "The connection to the server was lost.",
  [MediaError.MEDIA_ERR_DECODE]: "The video could not be decoded.",
  [MediaError.MEDIA_ERR_SRC_NOT_SUPPORTED]: "This browser cannot play the file.",
};

/** Plays a URL directly, which includes native HLS in Safari. */
export function attachFile({ video, source, signal, onReattached, onFatal }: AttachContext): void {
  const retries = new RetryBudget(RETRIES, RETRY_WINDOW_MS);

  video.addEventListener("error", () => {
    const code = video.error?.code ?? 0;
    const temporary = code === MediaError.MEDIA_ERR_NETWORK || code === MediaError.MEDIA_ERR_DECODE;
    const attempt = temporary ? retries.take() : null;
    if (attempt === null) {
      onFatal(MESSAGES[code] ?? "Playback failed.");
      return;
    }
    const timer = setTimeout(() => {
      video.src = source.url;
      onReattached();
    }, RETRY_DELAY_MS * attempt);
    signal.addEventListener("abort", () => clearTimeout(timer), { once: true });
  }, { signal });

  video.src = source.url;
}
