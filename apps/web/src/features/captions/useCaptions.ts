import { CAPTION_LANGUAGES, captionTrack, type CaptionEvent, type CaptionLanguage, type MediaItem, type PlaybackSource } from "@maggi-stream/core";
import { useEffect, useRef, useState } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { usePlatform } from "../../platform/platform.ts";
import { useToast } from "../../ui/Toast.tsx";
import type { PlaybackController } from "../player/controller.ts";
import { chooseCaptions, useCaptionChoice } from "./choice.ts";

export interface CaptionControls {
  /** Empty when no subtitles can be made for this film. */
  languages: readonly CaptionLanguage[];
  /** What is on, `null` for none. */
  active: CaptionLanguage | null;
  /** The language that waits for the download of the model. */
  asking: CaptionLanguage | null;
  select(language: CaptionLanguage | null): void;
  /** The answer to `asking`. */
  onModel(installed: boolean): void;
}

/** Subtitles that this computer makes from the sound. They replace the ones of the film. */
export function useCaptions(controller: PlaybackController, source: PlaybackSource | null, item: MediaItem): CaptionControls {
  const { captions: model } = usePlatform();
  const { t } = useLocale();
  const toast = useToast();
  const choice = useCaptionChoice(item);
  const [asking, setAsking] = useState<CaptionLanguage | null>(null);

  // While the next episode is loading, the source is still the one before.
  const possible = model !== null && source?.itemId === item.id && captionTrack(source) !== null;
  const active = possible && source.subtitleIndex === null ? choice : null;

  const announce = useRef<(event: CaptionEvent) => void>(() => undefined);
  const announced = useRef(false);
  useEffect(() => {
    announce.current = (event) => {
      if (event === "failed") toast(t.captions.stopped);
      // Later, after a jump, it only takes a moment.
      if (event === "working" && !announced.current) toast(t.captions.working);
      announced.current = true;
    };
  });
  const { backend } = controller;
  useEffect(() => backend.setCaptions?.(active, (event) => announce.current(event)), [backend, active]);

  const start = (language: CaptionLanguage) => {
    announced.current = false;
    chooseCaptions(item, language);
    if (source && source.subtitleIndex !== null) void controller.change({ subtitleIndex: null });
  };
  return {
    languages: possible ? CAPTION_LANGUAGES : [],
    active,
    asking,
    select(language) {
      if (language === null) return chooseCaptions(item, null);
      void model?.isInstalled().catch(() => false).then((installed) => (installed ? start(language) : setAsking(language)));
    },
    onModel(installed) {
      setAsking(null);
      if (installed && asking) start(asking);
    },
  };
}
