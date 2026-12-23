import type { PlaybackSource, RemoteSubtitle } from "@maggi-stream/core";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useApi } from "../../platform/platform.ts";
import { useMediaQueries } from "../media/queries.ts";
import type { PlaybackController } from "../player/controller.ts";
import { movedAudio, newSubtitle, subtitleOwner, waitForTrack } from "./newTrack.ts";

interface Job {
  subtitle: RemoteSubtitle;
  language: string;
  /** What was playing when the download began. */
  source: PlaybackSource;
}

export type DownloadState =
  | { step: "idle" }
  | { step: "downloading" | "waiting" | "late"; job: Job }
  | { step: "failed"; error: unknown };

/**
 * Lets Jellyfin download a subtitle, waits for the new track and switches to it.
 * Goes on while the dialog is closed and ends with the component.
 */
export function useSubtitleDownload(controller: PlaybackController, onFinished: (added: boolean) => void) {
  const api = useApi();
  const queries = useMediaQueries();
  const queryClient = useQueryClient();
  const [state, setState] = useState<DownloadState>({ step: "idle" });
  const running = useRef<AbortController | null>(null);
  const latest = useRef(onFinished);
  useEffect(() => {
    latest.current = onFinished;
  });
  useEffect(() => () => running.current?.abort(), []);

  const wait = async (job: Job, signal: AbortSignal) => {
    const { language, source } = job;
    setState({ step: "waiting", job });
    const found = await waitForTrack(
      async () => (await api.playback({ itemId: source.itemId, versionId: source.versionId })).version,
      (version) => newSubtitle(source.version.subtitles, version.subtitles, language),
      signal,
    );
    if (signal.aborted) return;
    if (!found) {
      setState({ step: "late", job });
      latest.current(false);
      return;
    }
    void queryClient.invalidateQueries({ queryKey: queries.item(source.itemId).queryKey });
    const current = controller.getSnapshot().source;
    // The viewer may have switched to another version in the meantime.
    if (current?.versionId === source.versionId) {
      void controller.change({
        subtitleIndex: found.track.index,
        audioIndex: movedAudio(current.version.audio, found.version.audio, current.audioIndex),
      });
    }
    setState({ step: "idle" });
    latest.current(true);
  };

  const run = async (task: (signal: AbortSignal) => Promise<void>) => {
    running.current?.abort();
    const abort = new AbortController();
    running.current = abort;
    try {
      await task(abort.signal);
    } catch (error) {
      if (abort.signal.aborted) return;
      setState({ step: "failed", error });
      latest.current(false);
    }
  };

  return {
    state,
    download: (job: Job) =>
      void run(async (signal) => {
        setState({ step: "downloading", job });
        await api.downloadSubtitle(subtitleOwner(job.source), job.subtitle.id);
        if (!signal.aborted) await wait(job, signal);
      }),
    /** Goes on waiting without a second download, which would count towards the limit of the provider. */
    keepWaiting: () => {
      if (state.step === "late") void run((signal) => wait(state.job, signal));
    },
  };
}
