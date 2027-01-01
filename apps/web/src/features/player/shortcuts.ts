import { useEffect, useRef } from "react";

export type ShortcutAction =
  | "play" | "back" | "forward" | "backLong" | "forwardLong" | "volumeUp" | "volumeDown" | "mute" | "fullscreen"
  | "popOut" | "subtitles" | "next" | "together" | "slower" | "faster" | "picture" | "compare" | "stats" | "help";

interface Shortcut {
  action: ShortcutAction;
  /** Values of `KeyboardEvent.key`, letters in lower case. */
  keys: readonly string[];
  /** How the keys are written in the overview. */
  display: readonly string[];
}

export const SHORTCUTS: readonly Shortcut[] = [
  { action: "play", keys: [" ", "k"], display: [" ", "K"] },
  { action: "back", keys: ["ArrowLeft"], display: ["←"] },
  { action: "forward", keys: ["ArrowRight"], display: ["→"] },
  { action: "backLong", keys: ["j"], display: ["J"] },
  { action: "forwardLong", keys: ["l"], display: ["L"] },
  { action: "volumeUp", keys: ["ArrowUp"], display: ["↑"] },
  { action: "volumeDown", keys: ["ArrowDown"], display: ["↓"] },
  { action: "mute", keys: ["m"], display: ["M"] },
  { action: "fullscreen", keys: ["f"], display: ["F"] },
  { action: "popOut", keys: ["o"], display: ["O"] },
  { action: "subtitles", keys: ["c"], display: ["C"] },
  { action: "next", keys: ["n"], display: ["N"] },
  { action: "together", keys: ["g"], display: ["G"] },
  { action: "slower", keys: ["<"], display: ["<"] },
  { action: "faster", keys: [">"], display: [">"] },
  { action: "picture", keys: ["p"], display: ["P"] },
  { action: "compare", keys: ["v"], display: ["V"] },
  { action: "stats", keys: ["i"], display: ["I"] },
  { action: "help", keys: ["?"], display: ["?"] },
];

/** Elements that need their keys themselves. */
function ownsKey(target: EventTarget | null, key: string, usesTab: boolean): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.closest("input, select, textarea, [role=menu], [role=dialog], [role=slider]")) return true;
  // Space presses a button only for keyboard users. After a mouse click it plays or pauses.
  return key === " " && usesTab && target.closest("button, a") !== null;
}

export function useShortcuts(actions: Record<ShortcutAction, () => void>, enabled: boolean): void {
  const latest = useRef(actions);
  useEffect(() => {
    latest.current = actions;
  });

  useEffect(() => {
    if (!enabled) return;
    let usesTab = false;
    const onPointerDown = () => {
      usesTab = false;
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Tab") usesTab = true;
      if (event.ctrlKey || event.metaKey || event.altKey || event.defaultPrevented) return;
      const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
      const shortcut = SHORTCUTS.find(({ keys }) => keys.includes(key));
      if (!shortcut || ownsKey(event.target, key, usesTab)) return;
      event.preventDefault();
      // Firefox would still press a focused button when the key is released.
      if (key === " " && event.target instanceof HTMLButtonElement) event.target.blur();
      latest.current[shortcut.action]();
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [enabled]);
}
