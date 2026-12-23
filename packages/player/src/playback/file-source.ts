import type { PlaybackProblem } from "@maggi-stream/core";
import { RetryBudget } from "../retry-budget.ts";
import type { AttachContext } from "./attachment.ts";

const RETRIES = 3;
const RETRY_WINDOW_MS = 60_000;
const RETRY_DELAY_MS = 800;

const PROBLEMS: Record<number, PlaybackProblem> = {
  [MediaError.MEDIA_ERR_NETWORK]: "connection-lost",
  [MediaError.MEDIA_ERR_DECODE]: "not-decodable",
  [MediaError.MEDIA_ERR_SRC_NOT_SUPPORTED]: "unsupported-file",
};

/** Plays a URL directly, which includes native HLS in Safari. */
export function attachFile({ video, source, signal, onReattached, onFatal }: AttachContext): void {
  const retries = new RetryBudget(RETRIES, RETRY_WINDOW_MS);

  video.addEventListener("error", () => {
    const code = video.error?.code ?? 0;
    const temporary = code === MediaError.MEDIA_ERR_NETWORK || code === MediaError.MEDIA_ERR_DECODE;
    const attempt = temporary ? retries.take() : null;
    if (attempt === null) {
      onFatal(PROBLEMS[code] ?? "unknown");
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
