import type { MediaVersion, PlaybackSource } from "@maggi-stream/core";
import { clsx } from "clsx";
import { Captions, Check, Search, Settings } from "lucide-react";
import { DropdownMenu } from "radix-ui";
import { useEffect, useState, type ReactNode } from "react";
import { Button, IconButton } from "../../ui/Button.tsx";
import { menuContentClass, menuIndicatorClass, menuItemClass, menuLabelClass } from "../../ui/menuStyles.ts";
import { useUser } from "../auth/session.ts";
import { QUALITY_OPTIONS, qualityBitrate, qualityValue } from "../settings/quality.ts";
import { settingsStore } from "../settings/store.ts";
import { FindSubtitles } from "../subtitles/FindSubtitles.tsx";
import { text as subtitleText } from "../subtitles/text.ts";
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
  const { audio, subtitles } = source.version;
  const { canManageSubtitles } = useUser();
  const [finding, setFinding] = useState(false);
  useEffect(() => onOpenChange(finding), [finding, onOpenChange]);
  const isMissing = canManageSubtitles && subtitles.length === 0;

  return (
    <>
      {isMissing && (
        <Button onClick={() => setFinding(true)} className="mr-1 max-lg:hidden"><Search />{subtitleText.find}</Button>
      )}
      <PlayerMenu label="Audio and subtitles" icon={<Captions />} onOpenChange={onOpenChange}>
        <Choice
          label="Subtitles"
          value={source.subtitleIndex === null ? NO_SUBTITLES : String(source.subtitleIndex)}
          options={[
            { value: NO_SUBTITLES, label: "Off" },
            ...subtitles.map(({ index, label, isText }) => ({
              value: String(index), label: isText ? label : `${label} (server converts video)`,
            })),
          ]}
          onChange={(value) => void controller.change({ subtitleIndex: value === NO_SUBTITLES ? null : Number(value) })}
        />
        {canManageSubtitles && (
          <DropdownMenu.Item className={clsx(menuItemClass, isMissing && "font-medium text-accent")} onSelect={() => setFinding(true)}>
            <Search aria-hidden className="absolute left-2" />{subtitleText.find}
          </DropdownMenu.Item>
        )}
        {audio.length > 0 && (
          <Choice
            label="Audio"
            value={String(source.audioIndex ?? "")}
            options={audio.map(({ index, label }) => ({ value: String(index), label }))}
            onChange={(value) => void controller.change({ audioIndex: Number(value) })}
          />
        )}
      </PlayerMenu>
      {canManageSubtitles && <FindSubtitles controller={controller} source={source} open={finding} onOpenChange={setFinding} />}
    </>
  );
}

export function PlaybackMenu({ controller, source, versions, onOpenChange }: Props & { versions: readonly MediaVersion[] }) {
  const rate = usePlayback(controller, ({ player }) => player.rate);

  const changeVersion = (id: string) => {
    const version = versions.find((candidate) => candidate.id === id);
    if (!version) return;
    // Track numbers belong to one version only.
    const { audioIndex, subtitleIndex } = preferredTracks(version, settingsStore.get().playback);
    void controller.change({ versionId: id, audioIndex, subtitleIndex });
  };

  return (
    <PlayerMenu label="Quality and speed" icon={<Settings />} onOpenChange={onOpenChange}>
      {versions.length > 1 && (
        <Choice
          label="Version"
          value={source.versionId}
          options={versions.map(({ id, name }) => ({ value: id, label: name }))}
          onChange={changeVersion}
        />
      )}
      <Choice
        label="Quality"
        value={qualityValue(controller.maxBitrate)}
        options={QUALITY_OPTIONS}
        onChange={(value) => void controller.change({ maxBitrate: qualityBitrate(value) ?? undefined })}
      />
      <Choice
        label="Speed"
        value={String(rate)}
        options={RATES.map((value) => ({ value: String(value), label: value === 1 ? "Normal" : `${value}×` }))}
        onChange={(value) => controller.backend.setRate(Number(value))}
      />
    </PlayerMenu>
  );
}
