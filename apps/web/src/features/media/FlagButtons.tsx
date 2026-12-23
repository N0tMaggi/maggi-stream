import type { MediaItem } from "@maggi-stream/core";
import { Check, Heart } from "lucide-react";
import { useEffect } from "react";
import { Button } from "../../ui/Button.tsx";
import { useToast } from "../../ui/Toast.tsx";
import { useItemFlag } from "./queries.ts";

function useFlagWithNotice(flag: "favorite" | "played", item: MediaItem) {
  const state = useItemFlag(flag, item);
  const toast = useToast();
  useEffect(() => {
    if (state.failed) toast("The change was not saved. Try again.");
  }, [state.failed, toast]);
  return state;
}

export function FavoriteButton({ item }: { item: MediaItem }) {
  const { value, toggle } = useFlagWithNotice("favorite", item);
  return (
    <Button onClick={toggle} aria-pressed={value}>
      <Heart className={value ? "fill-accent text-accent" : undefined} />
      Favorite
    </Button>
  );
}

export function PlayedButton({ item }: { item: MediaItem }) {
  const { value, toggle } = useFlagWithNotice("played", item);
  return (
    <Button onClick={toggle} aria-pressed={value}>
      <Check className={value ? "text-accent" : undefined} />
      {value ? "Played" : "Mark as played"}
    </Button>
  );
}
