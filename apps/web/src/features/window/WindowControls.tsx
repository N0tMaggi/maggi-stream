import { clsx } from "clsx";
import { Copy, Minus, Square, X } from "lucide-react";
import { useEffect, useSyncExternalStore, type ComponentProps } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { usePlatform, type WindowControls as Controls } from "../../platform/platform.ts";
import { useFullscreen } from "../player/fullscreen.ts";
import { isTitleBarArea } from "./titleBar.ts";

const WIDTH = "w-[138px]";

function useWindowControls(): Controls | null {
  const { windowControls } = usePlatform();
  return useFullscreen() ? null : windowControls;
}

/**
 * Window buttons in the top right corner of every screen. Nothing on the
 * website. Headers keep the corner free with `WindowControlsSpace`.
 */
export function WindowControls() {
  const controls = useWindowControls();
  return controls && <Buttons controls={controls} />;
}

/** Placeholder for the buttons inside a header. */
export function WindowControlsSpace({ className }: { className?: string }) {
  return useWindowControls() && <div aria-hidden className={clsx(WIDTH, "shrink-0 self-stretch", className)} />;
}

function Buttons({ controls }: { controls: Controls }) {
  const { t } = useLocale();
  const maximized = useSyncExternalStore(controls.subscribe, controls.isMaximized);

  useEffect(() => {
    const onMouseDown = (event: MouseEvent) => {
      if (event.button !== 0 || !isTitleBarArea(event)) return;
      // Otherwise the page would start to select text.
      event.preventDefault();
      if (event.detail === 2) controls.toggleMaximize();
      else if (event.detail === 1) controls.startDrag();
    };
    document.addEventListener("mousedown", onMouseDown);
    return () => document.removeEventListener("mousedown", onMouseDown);
  }, [controls]);

  return (
    <div role="group" aria-label={t.window.group} className={clsx("window-controls pointer-events-auto fixed top-0 right-0 z-[45] flex h-14 transition-opacity", WIDTH)}>
      <WindowButton aria-label={t.window.minimize} onClick={controls.minimize}><Minus /></WindowButton>
      <WindowButton aria-label={maximized ? t.window.restore : t.window.maximize} onClick={controls.toggleMaximize}>
        {maximized ? <Copy className="size-3.5 -scale-x-100" /> : <Square className="size-3.5" />}
      </WindowButton>
      <WindowButton aria-label={t.common.close} onClick={controls.close} className="hover:bg-danger hover:text-text"><X /></WindowButton>
    </div>
  );
}

function WindowButton({ className = "hover:bg-raised hover:text-text", ...props }: ComponentProps<"button">) {
  return (
    <button
      type="button"
      className={clsx("grid h-full flex-1 place-items-center text-muted transition-colors focus-visible:-outline-offset-2 [&_svg:not([class*='size-'])]:size-4", className)}
      {...props}
    />
  );
}
