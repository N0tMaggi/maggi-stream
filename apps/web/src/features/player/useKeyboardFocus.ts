import { useEffect, useRef, useState } from "react";

/**
 * Whether the focus inside an element was moved with the keyboard. `:focus-visible` is no
 * help here: it also matches a button that gets the focus back from a menu used with the mouse.
 */
export function useKeyboardFocus() {
  const [focused, setFocused] = useState(false);
  const withKeyboard = useRef(false);

  useEffect(() => {
    const onKey = () => {
      withKeyboard.current = true;
    };
    const onPointer = () => {
      withKeyboard.current = false;
      setFocused(false);
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("pointerdown", onPointer, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("pointerdown", onPointer, true);
    };
  }, []);

  return {
    focused,
    handlers: { onFocus: () => setFocused(withKeyboard.current), onBlur: () => setFocused(false) },
  };
}
