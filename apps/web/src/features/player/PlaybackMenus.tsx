import type { MediaVersion, PlaybackSource } from "@maggi-stream/core";
import { clsx } from "clsx";
import { Captions, Check, Search, Settings } from "lucide-react";
import { DropdownMenu } from "radix-ui";
import { useEffect, useState, type ReactNode } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { trackLabel } from "../../i18n/tracks.ts";
import { Button, IconButton } from "../../ui/Button.tsx";
import { menuContentClass, menuIndicatorClass, menuItemClass, menuLabelClass } from "../../ui/menuStyles.ts";
import { useUser } from "../auth/session.ts";
import { qualityBitrate, qualityOptions, qualityValue } from "../settings/quality.ts";
import { settingsStore } from "../settings/store.ts";
import { FindSubtitles } from "../subtitles/FindSubtitles.tsx";
import type { PlaybackController } from "./controller.ts";
import { RATES } from "./rates.ts";
import { preferredTracks } from "./startRequest.ts";
import { usePlayback } from "./usePlayer.ts";

interface MenuProps {
  label: string;
  icon: ReactNode;
  onOpenChange(open: boolean): void;
  children: ReactNode;
}

function PlayerMenu({ label, icon, onOpenChange, children }: MenuProps) {
  return (
    <DropdownMenu.Root onOpenChange={onOpenChange}>
      <DropdownMenu.Trigger asChild><IconButton label={label}>{icon}</IconButton></DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content side="top" align="end" sideOffset={12} collisionPadding={8} className={menuContentClass}>
          {children}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

interface ChoiceProps {
  label: string;
  value: string;
  options: readonly { value: string; label: string }[];
  onChange(value: string): void;
}

function Choice({ label, value, options, onChange }: ChoiceProps) {
  return (
    <DropdownMenu.RadioGroup value={value} onValueChange={onChange} aria-label={label}>
      <DropdownMenu.Label className={menuLabelClass}>{label}</DropdownMenu.Label>
      {options.map((option) => (
        <DropdownMenu.RadioItem key={option.value} value={option.value} className={menuItemClass}>
          <DropdownMenu.ItemIndicator className={menuIndicatorClass}><Check aria-hidden /></DropdownMenu.ItemIndicator>
          {option.label}
        </DropdownMenu.RadioItem>
      ))}
    </DropdownMenu.RadioGroup>
  );
}

const NO_SUBTITLES = "off";

interface Props {
  controller: PlaybackController;
  source: PlaybackSource;
  onOpenChange(open: boolean): void;
}

export function TracksMenu({ controller, source, onOpenChange }: Props) {
  const locale = useLocale();
  const { t } = locale;
  const { audio, subtitles } = source.version;
  const { canManageSubtitles } = useUser();
  const [finding, setFinding] = useState(false);
  useEffect(() => onOpenChange(finding), [finding, onOpenChange]);
  const isMissing = canManageSubtitles && subtitles.length === 0;

  return (
    <>
      {isMissing && (
        <Button onClick={() => setFinding(true)} className="mr-1 max-lg:hidden"><Search />{t.findSubtitles.find}</Button>
      )}
      <PlayerMenu label={t.player.audioAndSubtitles} icon={<Captions />} onOpenChange={onOpenChange}>
        <Choice
          label={t.player.subtitles}
          value={source.subtitleIndex === null ? NO_SUBTITLES : String(source.subtitleIndex)}
          options={[
            { value: NO_SUBTITLES, label: t.common.off },
            ...subtitles.map((track) => ({
              value: String(track.index),
              label: track.isText ? trackLabel(track, locale) : t.player.convertedTrack(trackLabel(track, locale)),
            })),
          ]}
          onChange={(value) => void controller.change({ subtitleIndex: value === NO_SUBTITLES ? null : Number(value) })}
        />
        {canManageSubtitles && (
          <DropdownMenu.Item className={clsx(menuItemClass, isMissing && "font-medium text-accent")} onSelect={() => setFinding(true)}>
            <Search aria-hidden className="absolute left-2" />{t.findSubtitles.find}
          </DropdownMenu.Item>
        )}
        {audio.length > 0 && (
          <Choice
            label={t.player.audio}
            value={String(source.audioIndex ?? "")}
            options={audio.map((track) => ({ value: String(track.index), label: trackLabel(track, locale) }))}
            onChange={(value) => void controller.change({ audioIndex: Number(value) })}
          />
        )}
      </PlayerMenu>
      {canManageSubtitles && <FindSubtitles controller={controller} source={source} open={finding} onOpenChange={setFinding} />}
    </>
  );
}

export function PlaybackMenu({ controller, source, versions, onOpenChange }: Props & { versions: readonly MediaVersion[] }) {
  const locale = useLocale();
  const { t, format } = locale;
  const rate = usePlayback(controller, ({ player }) => player.rate);

  const changeVersion = (id: string) => {
    const version = versions.find((candidate) => candidate.id === id);
    if (!version) return;
    // Track numbers belong to one version only.
    const { audioIndex, subtitleIndex } = preferredTracks(version, settingsStore.get().playback);
    void controller.change({ versionId: id, audioIndex, subtitleIndex });
  };

  return (
    <PlayerMenu label={t.player.qualityAndSpeed} icon={<Settings />} onOpenChange={onOpenChange}>
      {versions.length > 1 && (
        <Choice
          label={t.player.version}
          value={source.versionId}
          options={versions.map(({ id, name }) => ({ value: id, label: name }))}
          onChange={changeVersion}
        />
      )}
      <Choice
        label={t.player.quality}
        value={qualityValue(controller.maxBitrate)}
        options={qualityOptions(locale)}
        onChange={(value) => void controller.change({ maxBitrate: qualityBitrate(value) ?? undefined })}
      />
      <Choice
        label={t.player.speed}
        value={String(rate)}
        options={RATES.map((value) => ({ value: String(value), label: value === 1 ? t.player.normalSpeed : `${format.number(value)}×` }))}
        onChange={(value) => controller.backend.setRate(Number(value))}
      />
    </PlayerMenu>
  );
}
