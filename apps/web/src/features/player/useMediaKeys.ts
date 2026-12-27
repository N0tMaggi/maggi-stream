import type { MediaItem, MediaKey } from "@maggi-stream/core";
import { useEffect, useRef } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { episodeCode } from "../../lib/format.ts";
import type { PlaybackController } from "./controller.ts";

interface Actions {
  /** `null` when nothing follows. */
  next: (() => void) | null;
  previous(): void;
}

/** Media keys of keyboards and headsets, which also work while another window is in front. */
export function useMediaKeys(controller: PlaybackController, item: MediaItem, actions: Actions): void {
  const { t } = useLocale();
  const { backend } = controller;
  const latest = useRef(actions);
  useEffect(() => {
    latest.current = actions;
  });

  const title = `${episodeCode(item, t)} ${item.title}`.trim();
  const subtitle = item.seriesTitle ?? "";
  const next = actions.next !== null;
  useEffect(() => {
    const onKey = (key: MediaKey) => {
      const { status } = backend.getState();
      const playing = status === "playing" || status === "buffering";
      if (key === "next") latest.current.next?.();
      else if (key === "previous") latest.current.previous();
      else if (playing === (key === "pause")) controller.togglePlay();
    };
    backend.setMedia?.({ title, subtitle, next }, onKey);
  }, [controller, backend, title, subtitle, next]);
}
