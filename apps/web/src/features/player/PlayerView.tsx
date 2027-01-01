import { ApiError, type MediaItemDetails, type PopOutEvent } from "@maggi-stream/core";
import { clsx } from "clsx";
import { ArrowLeft, LoaderCircle } from "lucide-react";
import { useEffect, useRef, useState, type RefObject } from "react";
import { useLocation, useNavigate } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { errorMessage } from "../../lib/errors.ts";
import { episodeCode } from "../../lib/format.ts";
import { Button, IconButton } from "../../ui/Button.tsx";
import { usePlatform } from "../../platform/platform.ts";
import { useToast } from "../../ui/Toast.tsx";
import { ModelDialog } from "../captions/ModelDialog.tsx";
import { useCaptions } from "../captions/useCaptions.ts";
import { CompareDivider } from "../enhance/CompareDivider.tsx";
import { comparePreset, compareReason } from "../enhance/controls.ts";
import { PictureContextMenu } from "../enhance/PictureContextMenu.tsx";
import { PicturePanel } from "../enhance/PicturePanel.tsx";
import { copySettings } from "../enhance/presetFile.ts";
import { usePicture } from "../enhance/usePicture.ts";
import { GroupOverlay } from "../together/GroupOverlay.tsx";
import { TogetherDialog } from "../together/TogetherDialog.tsx";
import { useSettings } from "../settings/store.ts";
import { WindowControlsSpace } from "../window/WindowControls.tsx";
import { itemPath } from "../media/links.ts";
import { ControlBar } from "./ControlBar.tsx";
import { EndScreen } from "./EndScreen.tsx";
import { isBusy } from "./controller.ts";
import { leaveFullscreen, toggleFullscreen } from "./fullscreen.ts";
import { pictureInPictureAvailable, togglePictureInPicture } from "./pictureInPicture.ts";
import type { FilmWindow } from "./PlayerLayer.tsx";
import { NextOffer } from "./NextOffer.tsx";
import { neighbourRate } from "./rates.ts";
import { useShortcuts } from "./shortcuts.ts";
import { ShortcutsDialog } from "./ShortcutsDialog.tsx";
import { StatsOverlay } from "./StatsOverlay.tsx";
import { useIdle } from "./useIdle.ts";
import { useKeyboardFocus } from "./useKeyboardFocus.ts";
import { useMediaKeys } from "./useMediaKeys.ts";
import { useEpisodeBeside } from "./useEpisodeBeside.ts";
import { useAspect, usePlayback, type ReadyPlayer } from "./usePlayer.ts";
import { changeVolume, toggleMute } from "./volume.ts";

/** From here on, in seconds, the key for the previous title starts this one again. */
const RESTART_AFTER = 10;

interface Props {
  item: MediaItemDetails;
  player: ReadyPlayer;
  surface: RefObject<HTMLDivElement | null>;
  film: FilmWindow;
}

export function PlayerView({ item, player: { controller, capabilities }, surface, film }: Props) {
  const navigate = useNavigate();
  const { key: historyKey } = useLocation();
  const toast = useToast();
  const { t, format, pictureText } = useLocale();
  const { backend } = controller;

  const status = usePlayback(controller, ({ player }) => player.status);
  const phase = usePlayback(controller, (snapshot) => snapshot.phase);
  const source = usePlayback(controller, (snapshot) => snapshot.source);
  const fallback = usePlayback(controller, (snapshot) => snapshot.fallback);

  const size = usePlayback(controller, ({ player }) => player.picture);

  const { captions: captionModel, together } = usePlatform();
  const group = usePlayback(controller, (snapshot) => snapshot.group);
  const inGroup = usePlayback(controller, (snapshot) => snapshot.inGroup);
  const waiting = usePlayback(controller, (snapshot) => snapshot.waiting);
  const busy = usePlayback(controller, isBusy);
  const captions = useCaptions(controller, source, item);
  const aspect = useAspect(controller);
  const picture = usePicture({ itemId: item.id, seriesId: item.seriesId }, capabilities);
  const [split, setSplit] = useState(0.5);
  const [compareWanted, setCompareWanted] = useState(false);
  const comparing = compareWanted && picture.settings.engine === "custom" && compareReason(capabilities) === null;
  const [statsShown, setStatsShown] = useState(false);
  const [panelOpen, setPanelOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const [togetherOpen, setTogetherOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const keyboard = useKeyboardFocus();

  const pointerType = useRef("mouse");
  const controlBar = useRef<HTMLDivElement>(null);
  const subtitleScale = useSettings((state) => state.playback.subtitleScale);

  const episodeAfter = useEpisodeBeside(item, 1);
  const previous = useEpisodeBeside(item, -1);
  // In a group its list decides. An official app may have shuffled it, so nobody knows the title.
  const next = group ? null : episodeAfter;
  const hasNext = group ? group.hasNext : next !== null;
  const nextLabel = !hasNext ? null : next ? t.player.nextEpisodeTitle(next.title) : t.player.nextEpisode;
  const ended = status === "ended" && phase === "ready" && source?.itemId === item.id;
  const { idle, wake, sleep } = useIdle(status !== "playing" || menuOpen || panelOpen || helpOpen || togetherOpen || captions.asking !== null || keyboard.focused);

  const { settings } = picture;
  useEffect(() => backend.setEnhance(settings), [backend, settings]);
  const { poppedOut } = film;
  // The line between the two halves cannot be moved in the small window.
  useEffect(() => backend.setCompare(comparing && !poppedOut ? split : null), [backend, comparing, split, poppedOut]);
  useEffect(() => {
    backend.setSubtitleStyle?.({ scale: subtitleScale, coveredPixels: idle || poppedOut ? 0 : (controlBar.current?.offsetHeight ?? 0) });
  }, [backend, subtitleScale, idle, poppedOut]);
  useEffect(() => {
    if (fallback) toast(t.player.convertsNow);
  }, [fallback, toast, t]);

  // Without earlier pages in this tab, "back" would leave the app.
  const leave = () => void (historyKey === "default" ? navigate(itemPath(item), { replace: true }) : navigate(-1));
  const playNext = () => {
    if (!controller.ask({ type: "next" }) && next) film.show(next.id);
  };
  const playPrevious = () => {
    const canGoBack = (group ? group.hasPrevious : previous !== null) && backend.getState().positionSeconds < RESTART_AFTER;
    if (!canGoBack) controller.seek(0);
    else if (!controller.ask({ type: "previous" }) && previous) film.show(previous.id);
  };
  const copy = () => {
    copySettings(picture.preset ? pictureText.preset(picture.preset).name : t.presets.custom, settings).then(
      () => toast(t.picture.copied),
      () => toast(t.picture.copyRefused),
    );
  };
  const setComparing = (on: boolean) => {
    setCompareWanted(on);
    if (!on || settings.engine === "custom" || !comparePreset) return;
    picture.applyPreset(comparePreset);
    toast(t.picture.compareWith(pictureText.preset(comparePreset).name));
  };
  const toggleCompare = () => {
    const problem = compareReason(capabilities);
    if (problem) toast(t.picture.reasons[problem]);
    else setComparing(!comparing);
  };
  const toggleSubtitles = () => {
    if (!source) return;
    const [first] = source.version.subtitles;
    if (captions.active) captions.select(null);
    else if (source.subtitleIndex !== null) void controller.change({ subtitleIndex: null });
    else if (first) void controller.change({ subtitleIndex: first.index });
    else toast(t.player.noSubtitles);
  };
  const changeRate = (direction: 1 | -1) => {
    if (group) return toast(t.together.sameSpeed);
    const rate = neighbourRate(backend.getState().rate, direction);
    backend.setRate(rate);
    toast(t.player.speedChanged(`${format.number(rate)}×`));
  };
  const adjustVolume = (change: number) => {
    const { volume, muted } = backend.getState();
    changeVolume(backend, (muted ? 0 : volume) + change);
  };

  const onPopOutEvent = (event: PopOutEvent) => {
    switch (event.type) {
      case "togglePlay": return controller.togglePlay();
      case "toggleMute": return toggleMute(backend);
      case "skip": return controller.skip(event.seconds);
      case "seek": return controller.seek(event.seconds);
      case "louder": return adjustVolume(event.change);
      case "next": return playNext();
      case "return": return film.bringBack();
      case "close": return film.close();
    }
  };
  const latestPopOut = useRef(onPopOutEvent);
  useEffect(() => {
    latestPopOut.current = onPopOutEvent;
  });
  useEffect(() => backend.setPopOut?.(poppedOut, (event) => latestPopOut.current(event)), [backend, poppedOut]);
  // The small window has no room for an explanation.
  const { bringBack } = film;
  useEffect(() => {
    if (poppedOut && phase === "failed") bringBack();
  }, [poppedOut, phase, bringBack]);

  const popOut = () => {
    if (backend.setPopOut) {
      leaveFullscreen();
      film.popOut();
      leave();
    } else if (pictureInPictureAvailable(surface.current)) {
      void togglePictureInPicture(surface.current).catch(() => toast(t.player.pictureInPictureFailed));
    }
  };

  useShortcuts({
    play: () => controller.togglePlay(),
    back: () => controller.skip(-5),
    forward: () => controller.skip(5),
    backLong: () => controller.skip(-10),
    forwardLong: () => controller.skip(10),
    volumeUp: () => adjustVolume(0.05),
    volumeDown: () => adjustVolume(-0.05),
    mute: () => toggleMute(backend),
    fullscreen: toggleFullscreen,
    popOut,
    subtitles: toggleSubtitles,
    next: playNext,
    together: () => together && setTogetherOpen(true),
    slower: () => changeRate(-1),
    faster: () => changeRate(1),
    picture: () => setPanelOpen(!panelOpen),
    compare: toggleCompare,
    stats: () => setStatsShown(!statsShown),
    help: () => setHelpOpen(true),
  }, !poppedOut);

  useMediaKeys(controller, item, { next: hasNext ? playNext : null, previous: playPrevious });

  const onSurfaceClick = () => {
    if (pointerType.current === "mouse") controller.togglePlay();
    else if (idle) wake();
    else sleep();
  };

  const barClass = clsx(
    "absolute left-0 z-20 transition-opacity",
    panelOpen ? "right-0 sm:right-(--panel-width)" : "right-0",
    idle && "opacity-0",
  );

  return (
    <div
      data-controls={idle ? "hidden" : "visible"}
      className={clsx("absolute inset-0", idle && "cursor-none")}
      {...keyboard.handlers}
    >
      <PictureContextMenu
        picture={picture}
        comparing={comparing}
        onCompare={setComparing}
        statsShown={statsShown}
        onStats={setStatsShown}
        onOpenPanel={() => setPanelOpen(true)}
        onCopy={copy}
        onReset={picture.reset}
        onOpenChange={setMenuOpen}
      >
        <div
          data-testid="video-area"
          className="absolute inset-0 touch-manipulation select-none [-webkit-touch-callout:none]"
          onPointerDown={(event) => {
            pointerType.current = event.pointerType;
          }}
          onClick={onSurfaceClick}
          onDoubleClick={toggleFullscreen}
        />
      </PictureContextMenu>

      {comparing && (
        <CompareDivider surface={surface} aspect={aspect} frame={settings} split={split} onChange={setSplit} />
      )}
      {statsShown && <StatsOverlay controller={controller} picture={picture.label} />}
      {busy && (
        <div role="status" aria-label={t.player.loadingVideo} className="pointer-events-none absolute inset-0 grid place-items-center">
          <LoaderCircle aria-hidden className="size-10 animate-spin" />
        </div>
      )}
      {nextLabel && (
        <NextOffer
          controller={controller}
          label={nextLabel}
          onNext={playNext}
          className={clsx("absolute bottom-28 z-10 flex items-center gap-1", panelOpen ? "right-5 sm:right-[calc(var(--panel-width)+1.25rem)]" : "right-5")}
        />
      )}
      {phase === "failed" && <Failure controller={controller} onLeave={leave} />}
      {/* The next episode must not start for everybody just because this film is over. */}
      {ended && <EndScreen hasNext={hasNext} next={next} countdown={!inGroup} onNext={playNext} onReplay={() => controller.togglePlay()} onLeave={leave} />}
      {group && phase !== "failed" && (
        <GroupOverlay
          connected={group.connected}
          waiting={waiting && !ended}
          onStart={() => controller.ask({ type: "play" })}
          onLeave={() => together?.leave()}
        />
      )}

      <header className={clsx(barClass, "top-0 flex h-14 items-center gap-2 bg-bg/85 px-3 sm:px-5")}>
        <IconButton label={t.player.back} onClick={leave}><ArrowLeft /></IconButton>
        <h1 className="min-w-0 truncate text-sm font-medium">
          {item.kind === "episode" ? `${item.seriesTitle ?? ""} ${episodeCode(item, t)} ${item.title}` : item.title}
        </h1>
        <WindowControlsSpace className={clsx("-mr-3 ml-auto sm:-mr-5", panelOpen && "sm:hidden")} />
      </header>
      <div ref={controlBar} className={clsx(barClass, "bottom-0", panelOpen && "max-sm:hidden")}>
        <ControlBar
          controller={controller}
          captions={captions}
          versions={item.versions}
          nextLabel={nextLabel}
          onNext={playNext}
          pictureOpen={panelOpen}
          onPicture={() => setPanelOpen(!panelOpen)}
          onTogether={together && (() => setTogetherOpen(true))}
          onPopOut={
            backend.setPopOut || pictureInPictureAvailable(surface.current)
              ? { label: backend.setPopOut ? t.player.popOut : t.player.pictureInPicture, run: popOut }
              : null
          }
          onMenuOpenChange={setMenuOpen}
        />
      </div>
      {panelOpen && (
        <PicturePanel
          picture={picture}
          size={size}
          comparing={comparing}
          onCompare={setComparing}
          onCopy={copy}
          onReset={picture.reset}
          onClose={() => setPanelOpen(false)}
        />
      )}
      {captionModel && <ModelDialog model={captionModel} open={captions.asking !== null} onDone={captions.onModel} />}
      {together && <TogetherDialog together={together} open={togetherOpen} onOpenChange={setTogetherOpen} filmOpen />}
      <ShortcutsDialog open={helpOpen} onOpenChange={setHelpOpen} />
    </div>
  );
}

function Failure({ controller, onLeave }: { controller: ReadyPlayer["controller"]; onLeave(): void }) {
  const { t } = useLocale();
  const error = usePlayback(controller, (snapshot) => snapshot.error);
  const converted = usePlayback(controller, (snapshot) => snapshot.fallback);
  return (
    <div role="alert" className="absolute inset-0 z-10 grid place-items-center bg-bg p-6 text-center">
      <div className="grid max-w-md justify-items-center gap-3">
        <h2 className="text-lg font-semibold tracking-tight">{t.player.failed}</h2>
        <p className="text-sm text-muted">{error instanceof ApiError ? errorMessage(error, t) : t.player.problems[error ?? "unknown"]}</p>
        {converted && (
          <p className="text-sm text-muted">{t.player.bothFailed}</p>
        )}
        <div className="mt-2 flex gap-2">
          <Button variant="primary" onClick={() => void controller.retry()}>{t.common.tryAgain}</Button>
          <Button onClick={onLeave}>{t.player.closePlayer}</Button>
        </div>
      </div>
    </div>
  );
}
