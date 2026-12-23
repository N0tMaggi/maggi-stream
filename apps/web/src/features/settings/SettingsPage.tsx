import { BUILT_IN_PRESETS } from "@maggi-stream/core";
import type { ReactNode } from "react";
import { PageHeader } from "../../ui/PageHeader.tsx";
import { Select } from "../../ui/Select.tsx";
import { Switch } from "../../ui/Switch.tsx";
import { findPreset, pictureOf, samePicture, saveDefaultPicture, useOwnPresets } from "../enhance/pictureStore.ts";
import { LANGUAGES } from "./languages.ts";
import { OwnPresets } from "./OwnPresets.tsx";
import { QUALITY_OPTIONS, qualityBitrate, qualityValue } from "./quality.ts";
import { SUBTITLE_SCALES } from "./schema.ts";
import { updatePlaybackDefaults, useSettings } from "./store.ts";

const FROM_FILE = "";
const SUBTITLE_SIZES = SUBTITLE_SCALES.map((scale) => ({
  value: String(scale), label: scale === 1 ? "Normal" : `${Math.round(scale * 100)}%`,
}));
const LANGUAGE_OPTIONS = LANGUAGES.map(({ code, label }) => ({ value: code, label }));

export function Component() {
  const playback = useSettings((settings) => settings.playback);
  return (
    <div className="max-w-3xl">
      <PageHeader title="Settings" />
      <Section title="Picture">
        <DefaultPreset />
        <OwnPresets />
      </Section>
      <Section title="Playback">
        <Row title="Audio language" description="Used when the title has a matching track.">
          <Select
            label="Audio language"
            value={playback.audioLanguage ?? FROM_FILE}
            options={[{ value: FROM_FILE, label: "As in the file" }, ...LANGUAGE_OPTIONS]}
            onChange={(value) => updatePlaybackDefaults({ audioLanguage: value || null })}
          />
        </Row>
        <Row title="Subtitles" description="Shown from the start when the title has them.">
          <Select
            label="Subtitles"
            value={playback.subtitleLanguage ?? FROM_FILE}
            options={[{ value: FROM_FILE, label: "As in the file" }, { value: "off", label: "Off" }, ...LANGUAGE_OPTIONS]}
            onChange={(value) => updatePlaybackDefaults({ subtitleLanguage: value || null })}
          />
        </Row>
        <Row title="Subtitle size" description="Applies to text subtitles.">
          <Select
            label="Subtitle size"
            value={String(playback.subtitleScale)}
            options={SUBTITLE_SIZES}
            onChange={(value) => updatePlaybackDefaults({ subtitleScale: Number(value) })}
          />
        </Row>
        <Row title="Quality" description="A limit makes the server convert files above it. Original looks best.">
          <Select
            label="Quality"
            value={qualityValue(playback.maxBitrate)}
            options={QUALITY_OPTIONS}
            onChange={(value) => updatePlaybackDefaults({ maxBitrate: qualityBitrate(value) })}
          />
        </Row>
        <Row title="Play the next episode" description="Starts it a few seconds after an episode ends.">
          <Switch
            label="Play the next episode"
            checked={playback.autoplayNext}
            onChange={(autoplayNext) => updatePlaybackDefaults({ autoplayNext })}
          />
        </Row>
      </Section>
      <p className="text-sm text-muted">These settings are stored in this browser only.</p>
    </div>
  );
}

function DefaultPreset() {
  const picture = useSettings((settings) => settings.picture);
  const own = useOwnPresets();
  const preset = findPreset(own, picture.presetId);
  const isPreset = preset !== undefined && samePicture(preset.settings, picture.settings);
  const custom = { value: "", label: preset ? `${preset.name}, changed` : "Custom", disabled: true };
  return (
    <Row title="Default preset" description="Used for every title without its own picture settings.">
      <Select
        label="Default preset"
        value={isPreset ? preset.id : ""}
        options={[...(isPreset ? [] : [custom]), ...[...BUILT_IN_PRESETS, ...own].map(({ id, name }) => ({ value: id, label: name }))]}
        onChange={(id) => {
          const next = findPreset(own, id);
          if (next) saveDefaultPicture(pictureOf(next));
        }}
      />
    </Row>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className="mb-8">
      <h2 className="mb-3 text-lg font-semibold tracking-tight">{title}</h2>
      <div className="divide-y divide-line rounded-xl border border-line bg-surface">{children}</div>
    </section>
  );
}

function Row({ title, description, children }: { title: string; description: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3 p-4">
      <div className="min-w-0 flex-1 basis-60">
        <h3 className="text-sm font-medium">{title}</h3>
        <p className="mt-0.5 text-sm text-muted">{description}</p>
      </div>
      {children}
    </div>
  );
}
