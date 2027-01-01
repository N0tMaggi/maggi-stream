import { useEffect, useRef } from "react";
import { useLocale } from "../../i18n/locale.ts";
import type { Together, TogetherEvent } from "../../platform/platform.ts";
import { useToast } from "../../ui/Toast.tsx";
import { shortName } from "./people.ts";

interface Actions {
  /** Shows this title in the player, starting at `startSeconds`. */
  open(itemId: string, startSeconds: number): void;
  /** Closes the player. */
  stop(): void;
}

/** Does what the group wants from the page, and says who comes and goes. */
export function useGroupEvents(together: Together | null, actions: Actions): void {
  const { t } = useLocale();
  const toast = useToast();
  const onEvent = (event: TogetherEvent) => {
    switch (event.type) {
      case "open": return actions.open(event.itemId, event.startSeconds);
      case "stop": return actions.stop();
      case "joined": return toast(t.together.joined(shortName(event.name)));
      case "left": return toast(t.together.left(shortName(event.name)));
      case "problem": return toast(t.together.problems[event.problem]);
    }
  };
  const latest = useRef(onEvent);
  useEffect(() => {
    latest.current = onEvent;
  });
  useEffect(() => together?.subscribe((event) => latest.current(event)), [together]);
}
