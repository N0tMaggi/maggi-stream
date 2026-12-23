import { framePicture, type FrameSettings, type Size } from "@maggi-stream/core";
import { ChevronsLeftRight } from "lucide-react";
import { useEffect, useState, type PointerEvent, type RefObject } from "react";
import { useLocale } from "../../i18n/locale.ts";

interface Props {
  surface: RefObject<HTMLElement | null>;
  /** Width divided by height of the video. */
  aspect: number;
  frame: FrameSettings;
  split: number;
  onChange(split: number): void;
}

const STEP = 0.02;
const clamp = (value: number) => Math.min(1, Math.max(0, value));

/** The movable line between the original on the left and the enhanced picture on the right. */
export function CompareDivider({ surface, aspect, frame, split, onChange }: Props) {
  const { t } = useLocale();
  const [size, setSize] = useState<Size | null>(null);

  useEffect(() => {
    const element = surface.current;
    if (!element) return;
    const measure = () => setSize({ width: element.clientWidth, height: element.clientHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [surface]);

  if (!size) return null;
  // In device pixels like the players, so that the line sits exactly on the edge between both pictures.
  const device = { width: Math.round(size.width * devicePixelRatio), height: Math.round(size.height * devicePixelRatio) };
  const { visible } = framePicture(device, aspect, frame);
  const rect = {
    left: visible.x / devicePixelRatio, top: visible.y / devicePixelRatio,
    width: visible.width / devicePixelRatio, height: visible.height / devicePixelRatio,
  };

  const drag = (event: PointerEvent<HTMLElement>) => {
    if (!surface.current || !event.currentTarget.hasPointerCapture(event.pointerId)) return;
    const left = surface.current.getBoundingClientRect().left + rect.left;
    onChange(clamp((event.clientX - left) / rect.width));
  };
  const keys: Partial<Record<string, number>> = { ArrowLeft: split - STEP, ArrowRight: split + STEP, Home: 0, End: 1 };

  return (
    <div className="pointer-events-none absolute z-10" style={rect}>
      <div
        role="slider"
        tabIndex={0}
        aria-label={t.picture.splitPosition}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(split * 100)}
        onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
        onPointerMove={drag}
        onKeyDown={(event) => {
          const next = keys[event.key];
          if (next === undefined) return;
          event.preventDefault();
          onChange(clamp(next));
        }}
        className="pointer-events-auto absolute inset-y-0 -ml-5 w-10 cursor-ew-resize touch-none before:absolute before:inset-y-0 before:left-1/2 before:w-0.5 before:-translate-x-1/2 before:bg-text"
        style={{ left: `${split * 100}%` }}
      >
        <span className="absolute top-1/2 left-1/2 grid size-9 -translate-1/2 place-items-center rounded-full border border-border bg-surface">
          <ChevronsLeftRight aria-hidden className="size-4" />
        </span>
        <span aria-hidden className="absolute top-1/2 right-8 mt-7 rounded-md bg-bg/85 px-2 py-1 text-xs">{t.picture.original}</span>
        <span aria-hidden className="absolute top-1/2 left-8 mt-7 rounded-md bg-bg/85 px-2 py-1 text-xs">{t.picture.enhanced}</span>
      </div>
    </div>
  );
}
