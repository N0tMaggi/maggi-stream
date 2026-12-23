import type { MediaItem } from "@maggi-stream/core";
import { Check, Heart } from "lucide-react";
import { useEffect } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { Button } from "../../ui/Button.tsx";
import { useToast } from "../../ui/Toast.tsx";
import { useItemFlag } from "./queries.ts";

function useFlagWithNotice(flag: "favorite" | "played", item: MediaItem) {
  const state = useItemFlag(flag, item);
  const toast = useToast();
  const { t } = useLocale();
  useEffect(() => {
    if (state.failed) toast(t.media.changeNotSaved);
  }, [state.failed, toast, t]);
  return state;
}

export function FavoriteButton({ item }: { item: MediaItem }) {
  const { t } = useLocale();
  const { value, toggle } = useFlagWithNotice("favorite", item);
  return (
    <Button onClick={toggle} aria-pressed={value}>
      <Heart className={value ? "fill-accent text-accent" : undefined} />
      {t.media.favorite}
    </Button>
  );
}

export function PlayedButton({ item }: { item: MediaItem }) {
  const { t } = useLocale();
  const { value, toggle } = useFlagWithNotice("played", item);
  return (
    <Button onClick={toggle} aria-pressed={value}>
      <Check className={value ? "text-accent" : undefined} />
      {value ? t.media.played : t.media.markAsPlayed}
    </Button>
  );
}
