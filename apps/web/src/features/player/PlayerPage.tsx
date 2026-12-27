import type { MediaItemDetails } from "@maggi-stream/core";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, type CSSProperties, type ReactNode } from "react";
import { useParams, useSearchParams } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { errorMessage } from "../../lib/errors.ts";
import { usePlatform } from "../../platform/platform.ts";
import { ButtonLink } from "../../ui/Button.tsx";
import { ErrorState } from "../../ui/States.tsx";
import { mediaKey, useMediaQueries } from "../media/queries.ts";
import { settingsStore, useSettings } from "../settings/store.ts";
import type { PlaybackController } from "./controller.ts";
import { leaveFullscreen } from "./fullscreen.ts";
import { PlayerView } from "./PlayerView.tsx";
import { startRequest } from "./startRequest.ts";
import { usePlayer } from "./usePlayer.ts";

export function Component() {
  const { t } = useLocale();
  const { id = "" } = useParams();
  const { kind } = usePlatform();
  const details = useQuery(useMediaQueries().item(id));
  const surface = useRef<HTMLDivElement>(null);
  const { player, failed } = usePlayer(surface);
  const queryClient = useQueryClient();
  const subtitleScale = useSettings((settings) => settings.playback.subtitleScale);

  useStart(player?.controller ?? null, details.data);

  // The desktop app shows the video behind the page.
  useEffect(() => {
    if (kind !== "desktop") return;
    document.documentElement.classList.add("video-behind");
    return () => document.documentElement.classList.remove("video-behind");
  }, [kind]);

  useEffect(
    () => () => {
      leaveFullscreen();
      void queryClient.invalidateQueries({ queryKey: mediaKey });
    },
    [queryClient],
  );

  return (
    <main className={kind === "desktop" ? "group fixed inset-0 overflow-hidden" : "group fixed inset-0 overflow-hidden bg-bg"}>
      <title>{`${details.data?.title ?? t.player.title} - maggi-stream`}</title>
      {/* On phones the picture moves above the settings, so that changes stay visible. */}
      <div
        ref={surface}
        className="player-surface absolute inset-0 max-sm:group-has-[aside]:bottom-[58dvh]"
        style={{ "--subtitle-scale": subtitleScale } as CSSProperties}
      />
      {details.isError && (
        <Centered><ErrorState title={t.detail.failed} message={errorMessage(details.error, t)} onRetry={details.refetch} /></Centered>
      )}
      {failed && (
        <Centered>
          <ErrorState title={t.player.startFailed} message={t.player.startProblems[failed]} onRetry={() => location.reload()} />
          <ButtonLink to="/">{t.common.goHome}</ButtonLink>
        </Centered>
      )}
      {details.data && player && (
        <PlayerView key={id} item={details.data} player={player} surface={surface} />
      )}
    </main>
  );
}

/** Starts playback once per title, no matter how often its details are refreshed. */
function useStart(controller: PlaybackController | null, item: MediaItemDetails | undefined): void {
  const { preload } = usePlatform();
  const [params] = useSearchParams();
  const versionId = params.get("version");
  const start = params.get("start");
  const latest = useRef({ item, versionId, start });
  useEffect(() => {
    latest.current = { item, versionId, start };
  });

  const itemId = item?.id;
  useEffect(() => {
    const { item, versionId, start } = latest.current;
    if (!controller || !item || item.id !== itemId) return;
    const startSeconds = start !== null && Number.isFinite(Number(start)) ? Math.max(0, Number(start)) : null;
    const defaults = settingsStore.get().playback;
    const open = (maxBitrate: number | null) =>
      void controller.open(startRequest(item, { versionId, startSeconds }, { ...defaults, maxBitrate }));
    if (!preload || defaults.maxBitrate === null || (versionId && versionId !== item.versions[0]?.id)) return open(defaults.maxBitrate);
    // What is already here plays without the network, so the limit makes no sense for it.
    let cancelled = false;
    preload.status().then(({ films }) => films.some((film) => film.done && film.itemId === itemId), () => false).then((stored) => {
      if (!cancelled) open(stored ? null : defaults.maxBitrate);
    });
    return () => {
      cancelled = true;
    };
  }, [controller, itemId, preload]);
}

function Centered({ children }: { children: ReactNode }) {
  return <div className="absolute inset-0 z-20 grid content-center justify-items-center bg-bg p-6">{children}</div>;
}
