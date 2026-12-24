import type { CaptionLanguage, MediaItem } from "@maggi-stream/core";
import { useSyncExternalStore } from "react";

interface Choice {
  /** The series or the film the choice was made for. */
  titleId: string;
  language: CaptionLanguage;
}

let current: Choice | null = null;
const listeners = new Set<() => void>();

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => listeners.delete(listener);
};

const titleId = ({ id, seriesId }: Pick<MediaItem, "id" | "seriesId">) => seriesId ?? id;

/** Stays for the following episodes, until the app is closed. */
export function chooseCaptions(item: Pick<MediaItem, "id" | "seriesId">, language: CaptionLanguage | null): void {
  current = language && { titleId: titleId(item), language };
  listeners.forEach((listener) => listener());
}

export function useCaptionChoice(item: Pick<MediaItem, "id" | "seriesId">): CaptionLanguage | null {
  const choice = useSyncExternalStore(subscribe, () => current);
  return choice?.titleId === titleId(item) ? choice.language : null;
}
