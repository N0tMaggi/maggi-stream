import type { MediaVersion } from "@maggi-stream/core";
import {
  Maximize, Minimize, Pause, PictureInPicture2, Play, RotateCcw, RotateCw, SkipForward, SlidersHorizontal, Users, Volume1, Volume2, VolumeX,
} from "lucide-react";
import { PictureSizeText } from "../enhance/PictureSizeText.tsx";
import { useLocale } from "../../i18n/locale.ts";
import { formatTime } from "../../lib/format.ts";
import { IconButton } from "../../ui/Button.tsx";
import { Slider } from "../../ui/Slider.tsx";
import { peopleIn } from "../together/people.ts";
import type { CaptionControls } from "../captions/useCaptions.ts";
import { isRunning, type PlaybackController } from "./controller.ts";
import { fullscreenAvailable, toggleFullscreen, useFullscreen } from "./fullscreen.ts";
import { PlaybackMenu, TracksMenu } from "./PlaybackMenus.tsx";
import { SeekBar } from "./SeekBar.tsx";
import { usePlayback } from "./usePlayer.ts";
import { changeVolume, toggleMute } from "./volume.ts";

interface Props {
  controller: PlaybackController;
  captions: CaptionControls;
  versions: readonly MediaVersion[];
  /** `null` when nothing follows. */
  nextLabel: string | null;
  onNext(): void;
  pictureOpen: boolean;
  onPicture(): void;
  /** `null` where nobody can watch together. */
  onTogether: (() => void) | null;
  /** Shows the film in a small window. `null` where that is not possible. */
  onPopOut: { label: string; run(): void } | null;
  onMenuOpenChange(open: boolean): void;
}

export function ControlBar({
  controller, captions, versions, nextLabel, onNext, pictureOpen, onPicture, onTogether, onPopOut, onMenuOpenChange,
}: Props) {
  const { t, format } = useLocale();
  const active = usePlayback(controller, isRunning);
  const people = usePlayback(controller, ({ group }) => (group?.group ? peopleIn(group.group).length : null));
  const source = usePlayback(controller, (snapshot) => snapshot.source);
  const size = usePlayback(controller, ({ player }) => player.picture);
  const fullscreen = useFullscreen();

  return (
    <div className="@container bg-bg/85 px-3 pt-2 pb-[max(0.5rem,env(safe-area-inset-bottom))] sm:px-5">
      <SeekBar controller={controller} />
      <div className="mt-1 flex items-center sm:gap-1">
        <IconButton label={active ? t.player.pause : t.player.play} onClick={() => controller.togglePlay()}>
          {active ? <Pause className="fill-current" /> : <Play className="fill-current" />}
        </IconButton>
        <IconButton label={t.player.backSeconds(10)} onClick={() => controller.skip(-10)} className="max-sm:hidden"><RotateCcw /></IconButton>
        <IconButton label={t.player.forwardSeconds(10)} onClick={() => controller.skip(10)} className="max-sm:hidden"><RotateCw /></IconButton>
        {nextLabel && <IconButton label={nextLabel} onClick={onNext}><SkipForward /></IconButton>}
        <Volume controller={controller} />
        <Time controller={controller} />
        <div className="flex-1" />
        {/* Where there is no room, the picture panel shows it too. */}
        {size && <div className="mr-2 @max-2xl:hidden"><PictureSizeText picture={size} /></div>}
        {source && <TracksMenu controller={controller} source={source} captions={captions} onOpenChange={onMenuOpenChange} />}
        {source && <PlaybackMenu controller={controller} source={source} versions={versions} onOpenChange={onMenuOpenChange} />}
        {onTogether && (
          <IconButton
            label={people === null ? t.together.title : t.together.titleInGroup(format.number(people))}
            aria-haspopup="dialog"
            onClick={onTogether}
            className={people === null ? undefined : "text-accent!"}
          >
            <Users />
          </IconButton>
        )}
        <IconButton label={t.picture.settings} active={pictureOpen} onClick={onPicture}><SlidersHorizontal /></IconButton>
        {onPopOut && (
          <IconButton label={onPopOut.label} onClick={onPopOut.run} className="max-sm:hidden"><PictureInPicture2 /></IconButton>
        )}
        {fullscreenAvailable() && (
          <IconButton label={fullscreen ? t.player.leaveFullscreen : t.player.fullscreen} onClick={toggleFullscreen}>
            {fullscreen ? <Minimize /> : <Maximize />}
          </IconButton>
        )}
      </div>
    </div>
  );
}

function Time({ controller }: { controller: PlaybackController }) {
  const position = usePlayback(controller, ({ player }) => Math.floor(player.positionSeconds));
  const duration = usePlayback(controller, ({ player }) => player.durationSeconds);
  return (
    <span className="ml-2 text-xs whitespace-nowrap tabular-nums sm:text-sm">
      {formatTime(position)} <span className="text-muted">/ {formatTime(duration)}</span>
    </span>
  );
}

function Volume({ controller }: { controller: PlaybackController }) {
  const { t, format } = useLocale();
  const volume = usePlayback(controller, ({ player }) => player.volume);
  const muted = usePlayback(controller, ({ player }) => player.muted);
  const shown = muted ? 0 : volume;
  const Icon = shown === 0 ? VolumeX : shown < 0.5 ? Volume1 : Volume2;
  return (
    <div className="flex items-center max-sm:hidden">
      <IconButton label={muted ? t.player.unmute : t.player.mute} onClick={() => toggleMute(controller.backend)}><Icon /></IconButton>
      <Slider
        label={t.player.volume}
        aria-valuetext={format.percent(shown)}
        value={shown}
        min={0}
        max={1}
        step={0.05}
        onChange={(value) => changeVolume(controller.backend, value)}
        className="w-24"
      />
    </div>
  );
}
