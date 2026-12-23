import { useLayoutEffect, useRef, type ReactNode } from "react";
import { ScrollRestoration, useLocation } from "react-router";
import { usePlatform } from "../../platform/platform.ts";

/**
 * The website scrolls as a whole. With window buttons in the header the content
 * scrolls below it, since a scroll bar over the full height would take their corner.
 */
export function PageScroll({ children }: { children: ReactNode }) {
  if (usePlatform().windowControls) return <ScrollArea>{children}</ScrollArea>;
  return (
    <>
      {children}
      <ScrollRestoration />
    </>
  );
}

const positions = new Map<string, number>();

function ScrollArea({ children }: { children: ReactNode }) {
  const { key } = useLocation();
  const area = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (area.current) area.current.scrollTop = positions.get(key) ?? 0;
  }, [key]);

  return (
    <div
      ref={area}
      onScroll={(event) => {
        if (event.target === event.currentTarget) positions.set(key, event.currentTarget.scrollTop);
      }}
      className="flex h-[calc(100dvh-3.5rem)] flex-col overflow-y-auto"
    >
      {children}
    </div>
  );
}
