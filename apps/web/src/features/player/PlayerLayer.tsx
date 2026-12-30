import { lazy, Suspense, useCallback, useState } from "react";
import { useLocation, useMatch, useNavigate } from "react-router";
import { playPath } from "../media/links.ts";

const PlayerPage = lazy(() => import("./PlayerPage.tsx"));

/** Where the film is shown: in the page, or in a window of its own while the page shows something else. */
export interface FilmWindow {
  poppedOut: boolean;
  /** To be followed by leaving the page of the player. */
  popOut(): void;
  bringBack(): void;
  /** Ends the film while it has its own window. */
  close(): void;
  /** Goes on with another title in the same place. */
  show(itemId: string): void;
}

interface Film {
  id: string;
  search: string;
}

/**
 * Lies above all pages, so that a film in its own window goes on while the pages change.
 * The address `/play/:id` always brings the film back into the page.
 */
export function PlayerLayer() {
  const navigate = useNavigate();
  const routed = useMatch("/play/:id")?.params.id;
  const { search } = useLocation();
  const [film, setFilm] = useState<Film | null>(null);
  // "leaving" until the page of the player is gone.
  const [popOut, setPopOut] = useState<"no" | "leaving" | "open">("no");

  let nextPopOut = popOut;
  if (popOut === "leaving" && routed === undefined) nextPopOut = "open";
  else if (popOut === "open" && routed !== undefined) nextPopOut = "no";
  if (nextPopOut !== popOut) setPopOut(nextPopOut);

  let next = film;
  if (nextPopOut === "no") {
    if (routed === undefined) next = null;
    // The film that comes back goes on where it is.
    else if (film?.id !== routed || (search && search !== film.search)) next = { id: routed, search };
  }
  if (next !== film) setFilm(next);

  const id = film?.id;
  const bringBack = useCallback(() => {
    if (id !== undefined) void navigate(playPath(id));
  }, [navigate, id]);

  if (!next) return null;
  const poppedOut = nextPopOut !== "no";
  const actions: FilmWindow = {
    poppedOut,
    popOut: () => setPopOut("leaving"),
    bringBack,
    close: () => setPopOut("no"),
    show: (itemId) => {
      if (poppedOut) setFilm({ id: itemId, search: "" });
      else void navigate(playPath(itemId), { replace: true });
    },
  };
  return <Suspense><PlayerPage id={next.id} search={next.search} film={actions} /></Suspense>;
}
