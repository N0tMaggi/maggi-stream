import { useCallback, useLayoutEffect, useRef, useState } from "react";

const GAP_X = 16;
const GAP_Y = 24;
const CAPTION_HEIGHT = 48;
const MIN_CARD_WIDTH = 150;
const MIN_COLUMNS = 2;
const OVERSCAN_ROWS = 2;

/** Lets a page that is opened again reserve its height before the first measurement. */
let lastWidth = 1200;

interface Range {
  firstRow: number;
  lastRow: number;
}

function layoutFor(width: number) {
  const columns = Math.max(MIN_COLUMNS, Math.floor((width + GAP_X) / (MIN_CARD_WIDTH + GAP_X)));
  const cardWidth = (width - GAP_X * (columns - 1)) / columns;
  return { columns, rowHeight: cardWidth * 1.5 + CAPTION_HEIGHT + GAP_Y };
}

/** Works out which rows of a poster grid are near the visible part of the page. */
export function useGridWindow() {
  const container = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(lastWidth);
  const [range, setRange] = useState<Range>({ firstRow: 0, lastRow: 6 });
  const { columns, rowHeight } = layoutFor(width);

  const update = useCallback(() => {
    if (!container.current) return;
    const { top } = container.current.getBoundingClientRect();
    const firstRow = Math.max(0, Math.floor(-top / rowHeight) - OVERSCAN_ROWS);
    const lastRow = Math.max(0, Math.ceil((window.innerHeight - top) / rowHeight) + OVERSCAN_ROWS);
    setRange((range) => (range.firstRow === firstRow && range.lastRow === lastRow ? range : { firstRow, lastRow }));
  }, [rowHeight]);

  useLayoutEffect(() => {
    const element = container.current;
    if (!element) return;
    const measure = () => {
      if (element.clientWidth > 0) setWidth((lastWidth = element.clientWidth));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  useLayoutEffect(() => {
    update();
    // Captured, because in the desktop app a container scrolls instead of the window.
    window.addEventListener("scroll", update, { passive: true, capture: true });
    window.addEventListener("resize", update);
    return () => {
      window.removeEventListener("scroll", update, { capture: true });
      window.removeEventListener("resize", update);
    };
  }, [update]);

  return { container, columns, rowHeight, gapX: GAP_X, gapY: GAP_Y, ...range };
}
