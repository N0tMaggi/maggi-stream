import { ChevronLeft, ChevronRight } from "lucide-react";
import { Children, useId, useRef, type ReactNode } from "react";
import { Link } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { IconButton } from "../../ui/Button.tsx";
import { Skeleton } from "../../ui/States.tsx";

type Shape = "poster" | "wide";
const WIDTH: Record<Shape, string> = { poster: "w-32 sm:w-40", wide: "w-60 sm:w-72" };

interface Props {
  title: string;
  /** Makes the heading a link to the full list. */
  to?: string;
  shape: Shape;
  loading?: boolean;
  children?: ReactNode;
}

export function MediaRow({ title, to, shape, loading = false, children }: Props) {
  const { t } = useLocale();
  const headingId = useId();
  const list = useRef<HTMLUListElement>(null);
  const scroll = (direction: 1 | -1) =>
    list.current?.scrollBy({ left: direction * list.current.clientWidth * 0.8, behavior: "smooth" });

  return (
    <section aria-labelledby={headingId} aria-busy={loading}>
      <div className="mb-3 flex items-center justify-between">
        <h2 id={headingId} className="text-lg font-semibold tracking-tight">
          {to ? <Link to={to} className="rounded hover:underline">{title}</Link> : title}
        </h2>
        <div className="flex max-sm:hidden">
          <IconButton label={t.media.scrollBack(title)} onClick={() => scroll(-1)}><ChevronLeft /></IconButton>
          <IconButton label={t.media.scrollForward(title)} onClick={() => scroll(1)}><ChevronRight /></IconButton>
        </div>
      </div>
      <ul ref={list} className="-m-1 flex gap-4 overflow-x-auto scroll-smooth p-1 [scrollbar-width:none]">
        {loading
          ? Array.from({ length: 8 }, (_, index) => (
              <li key={index} className={`${WIDTH[shape]} shrink-0`}>
                <Skeleton className={shape === "poster" ? "aspect-2/3" : "aspect-video"} />
                <Skeleton className="mt-2 h-4 w-3/4" />
              </li>
            ))
          : Children.map(children, (child) => <li className={`${WIDTH[shape]} shrink-0`}>{child}</li>)}
      </ul>
    </section>
  );
}
