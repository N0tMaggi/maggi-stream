import type { PlaybackProblem, PlaybackSource } from "@maggi-stream/core";

/** What an attached source may tell its session. */
export interface AttachContext {
  video: HTMLVideoElement;
  source: PlaybackSource;
  /** Aborted as soon as the source is replaced. */
  signal: AbortSignal;
  /** Where playback should start or continue after a recovery. */
  resumeAt: () => number;
  /** The element was reloaded and needs `play()` again. */
  onReattached: () => void;
  onFatal: (problem: PlaybackProblem) => void;
}
