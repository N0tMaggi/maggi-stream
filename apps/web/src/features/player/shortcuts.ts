import { useEffect, useRef } from "react";

export type ShortcutAction =
  | "play" | "back" | "forward" | "backLong" | "forwardLong" | "volumeUp" | "volumeDown" | "mute" | "fullscreen"
  | "subtitles" | "next" | "slower" | "faster" | "picture" | "compare" | "stats" | "help";

interface Shortcut {
  action: ShortcutAction;
  /** Values of `KeyboardEvent.key`, letters in lower case. */
  keys: readonly string[];
  /** How the keys are written in the overview. */
  display: readonly string[];
  label: string;
}

export const SHORTCUTS: readonly Shortcut[] = [
  { action: "play", keys: [" ", "k"], display: ["Space", "K"], label: "Play or pause" },
  { action: "back", keys: ["ArrowLeft"], display: ["←"], label: "Back 5 seconds" },
  { action: "forward", keys: ["ArrowRight"], display: ["→"], label: "Forward 5 seconds" },
  { action: "backLong", keys: ["j"], display: ["J"], label: "Back 10 seconds" },
  { action: "forwardLong", keys: ["l"], display: ["L"], label: "Forward 10 seconds" },
  { action: "volumeUp", keys: ["ArrowUp"], display: ["↑"], label: "Volume up" },
  { action: "volumeDown", keys: ["ArrowDown"], display: ["↓"], label: "Volume down" },
  { action: "mute", keys: ["m"], display: ["M"], label: "Mute" },
  { action: "fullscreen", keys: ["f"], display: ["F"], label: "Full screen" },
  { action: "subtitles", keys: ["c"], display: ["C"], label: "Subtitles on or off" },
  { action: "next", keys: ["n"], display: ["N"], label: "Next episode" },
  { action: "slower", keys: ["<"], display: ["<"], label: "Slower" },
  { action: "faster", keys: [">"], display: [">"], label: "Faster" },
  { action: "picture", keys: ["p"], display: ["P"], label: "Picture settings" },
  { action: "compare", keys: ["v"], display: ["V"], label: "Compare with the original" },
  { action: "stats", keys: ["i"], display: ["I"], label: "Statistics" },
  { action: "help", keys: ["?"], display: ["?"], label: "This overview" },
];

/** Elements that need their keys themselves. */
function ownsKey(target: EventTarget | null, key: string, usesTab: boolean): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.closest("input, select, textarea, [role=menu], [role=dialog], [role=slider]")) return true;
  // Space presses a button only for keyboard users. After a mouse click it plays or pauses.
  return key === " " && usesTab && target.closest("button, a") !== null;
}

export function useShortcuts(actions: Record<ShortcutAction, () => void>): void {
  const latest = useRef(actions);
  useEffect(() => {
    latest.current = actions;
  });

  useEffect(() => {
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
  }, []);
}
