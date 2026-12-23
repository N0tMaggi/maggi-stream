import { useCallback, useEffect, useRef, useState } from "react";

const IDLE_MS = 3000;

/** True after a while without input. Never while `keepAwake` is set. */
export function useIdle(keepAwake: boolean) {
  const [idle, setIdle] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  const wake = useCallback(() => {
    setIdle(false);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setIdle(true), IDLE_MS);
  }, []);

  const sleep = useCallback(() => {
    clearTimeout(timer.current);
    setIdle(true);
  }, []);

  useEffect(() => {
    wake();
    // Touch is left out: there a tap shows and hides the controls.
    const onPointer = (event: PointerEvent) => {
      if (event.pointerType === "mouse") wake();
    };
    window.addEventListener("pointermove", onPointer);
    window.addEventListener("keydown", wake);
    return () => {
      clearTimeout(timer.current);
      window.removeEventListener("pointermove", onPointer);
      window.removeEventListener("keydown", wake);
    };
  }, [wake, keepAwake]);

  return { idle: idle && !keepAwake, wake, sleep };
}
