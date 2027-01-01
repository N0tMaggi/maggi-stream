import { lazy, Suspense, useCallback, useRef, useState } from "react";
import { useLocation, useMatch, useNavigate } from "react-router";
import { usePlatform } from "../../platform/platform.ts";
import { playPath } from "../media/links.ts";
import { useGroupEvents } from "../together/useGroupEvents.ts";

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

/** Where a group starts a title. Goes before everything that is known about resuming it. */
export interface GroupStart {
  seconds: number;
  /** Another one for every start, also of the same title. */
  key: string;
}

interface Film {
  id: string;
  search: string;
  start: GroupStart | null;
}

/** What `useGroupEvents` leaves in the history. The address stays the usual one. */
function startFromState(state: unknown, key: string): GroupStart | null {
  const { groupStart } = (typeof state === "object" && state !== null ? state : {}) as { groupStart?: unknown };
  return typeof groupStart === "number" ? { seconds: groupStart, key } : null;
}

/**
 * Lies above all pages, so that a film in its own window goes on while the pages change.
 * The address `/play/:id` always brings the film back into the page.
 */
export function PlayerLayer() {
  const navigate = useNavigate();
  const routed = useMatch("/play/:id")?.params.id;
  const { search, state, key: historyKey } = useLocation();
  const { together } = usePlatform();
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
    else {
      const start = startFromState(state, historyKey);
      const isNew = film?.id !== routed || (search !== "" && search !== film.search) || (start !== null && start.key !== film.start?.key);
      // The film that comes back goes on where it is.
      if (isNew) next = { id: routed, search, start };
    }
  }
  if (next !== film) setFilm(next);

  const id = film?.id;
  const bringBack = useCallback(() => {
    if (id !== undefined) void navigate(playPath(id));
  }, [navigate, id]);

  const poppedOut = nextPopOut !== "no";
  const starts = useRef(0);
  useGroupEvents(together, {
    open(itemId, seconds) {
      if (poppedOut) setFilm({ id: itemId, search: "", start: { seconds, key: `own-window-${++starts.current}` } });
      else void navigate(playPath(itemId), { replace: routed !== undefined, state: { groupStart: seconds } });
    },
    stop() {
      if (poppedOut) setPopOut("no");
      // Without earlier pages, "back" would leave the app.
      else if (routed !== undefined && historyKey === "default") void navigate(`/item/${encodeURIComponent(routed)}`, { replace: true });
      else if (routed !== undefined) void navigate(-1);
    },
  });

  if (!next) return null;
  const actions: FilmWindow = {
    poppedOut,
    popOut: () => setPopOut("leaving"),
    bringBack,
    close: () => setPopOut("no"),
    show: (itemId) => {
      if (poppedOut) setFilm({ id: itemId, search: "", start: null });
      else void navigate(playPath(itemId), { replace: true });
    },
  };
  return <Suspense><PlayerPage id={next.id} search={next.search} start={next.start} film={actions} /></Suspense>;
}
