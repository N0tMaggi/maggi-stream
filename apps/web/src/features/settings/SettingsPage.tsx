import { BUILT_IN_PRESETS } from "@maggi-stream/core";
import type { ReactNode } from "react";
import { LanguageSelect } from "../../i18n/LanguageSelect.tsx";
import { useLocale } from "../../i18n/locale.ts";
import { usePlatform } from "../../platform/platform.ts";
import { PageHeader } from "../../ui/PageHeader.tsx";
import { Select } from "../../ui/Select.tsx";
import { Switch } from "../../ui/Switch.tsx";
import { findPreset, pictureOf, samePicture, saveDefaultPicture, useOwnPresets } from "../enhance/pictureStore.ts";
import { LANGUAGES } from "./languages.ts";
import { OwnPresets } from "./OwnPresets.tsx";
import { qualityBitrate, qualityOptions, qualityValue } from "./quality.ts";
import { SUBTITLE_SCALES } from "./schema.ts";
import { updatePlaybackDefaults, useSettings } from "./store.ts";

const FROM_FILE = "";

export function Component() {
  const locale = useLocale();
  const { t, format } = locale;
  const playback = useSettings((settings) => settings.playback);
  const { kind } = usePlatform();
  const languages = LANGUAGES.map(({ code }) => ({ value: code, label: format.languageName(code) }));
  const subtitleSizes = SUBTITLE_SCALES.map((scale) => ({
    value: String(scale), label: scale === 1 ? t.settings.normalSize : format.percent(scale),
  }));
  return (
    <div className="@container mx-auto max-w-6xl">
      <PageHeader title={t.shell.settings} />
      {/* Two columns as soon as both have room, otherwise one below the other. */}
      <div className="mx-auto grid max-w-3xl items-start gap-x-8 @4xl:max-w-none @4xl:grid-cols-2">
        <div>
          <Section title={t.settings.picture}>
            <DefaultPreset />
            <OwnPresets />
          </Section>
          <Section title={t.settings.playback}>
            <Row title={t.settings.quality} description={t.settings.qualityHint}>
              <Select
                label={t.settings.quality}
                value={qualityValue(playback.maxBitrate)}
                options={qualityOptions(locale)}
                onChange={(value) => updatePlaybackDefaults({ maxBitrate: qualityBitrate(value) })}
              />
            </Row>
            <Row title={t.settings.autoplayNext} description={t.settings.autoplayNextHint}>
              <Switch
                label={t.settings.autoplayNext}
                checked={playback.autoplayNext}
                onChange={(autoplayNext) => updatePlaybackDefaults({ autoplayNext })}
              />
            </Row>
          </Section>
        </div>
        <div>
          <Section title={t.settings.audioAndSubtitles}>
            <Row title={t.settings.audioLanguage} description={t.settings.audioLanguageHint}>
              <Select
                label={t.settings.audioLanguage}
                value={playback.audioLanguage ?? FROM_FILE}
                options={[{ value: FROM_FILE, label: t.settings.asInFile }, ...languages]}
                onChange={(value) => updatePlaybackDefaults({ audioLanguage: value || null })}
              />
            </Row>
            <Row title={t.settings.subtitles} description={t.settings.subtitlesHint}>
              <Select
                label={t.settings.subtitles}
                value={playback.subtitleLanguage ?? FROM_FILE}
                options={[{ value: FROM_FILE, label: t.settings.asInFile }, { value: "off", label: t.common.off }, ...languages]}
                onChange={(value) => updatePlaybackDefaults({ subtitleLanguage: value || null })}
              />
            </Row>
            <Row title={t.settings.subtitleSize} description={t.settings.subtitleSizeHint}>
              <Select
                label={t.settings.subtitleSize}
                value={String(playback.subtitleScale)}
                options={subtitleSizes}
                onChange={(value) => updatePlaybackDefaults({ subtitleScale: Number(value) })}
              />
            </Row>
          </Section>
          <Section title={t.settings.general}>
            <Row title={t.language.label} description={t.language.description}>
              <LanguageSelect />
            </Row>
          </Section>
        </div>
      </div>
      <p className="mx-auto max-w-3xl text-sm text-muted @4xl:max-w-none">
        {kind === "desktop" ? t.settings.storedOnPc : t.settings.storedInBrowser}
      </p>
    </div>
  );
}

function DefaultPreset() {
  const { t, pictureText } = useLocale();
  const picture = useSettings((settings) => settings.picture);
  const own = useOwnPresets();
  const preset = findPreset(own, picture.presetId);
  const isPreset = preset !== undefined && samePicture(preset.settings, picture.settings);
  const custom = {
    value: "", label: preset ? t.presets.changedName(pictureText.preset(preset).name) : t.presets.custom, disabled: true,
  };
  return (
    <Row title={t.settings.defaultPreset} description={t.settings.defaultPresetHint}>
      <Select
        label={t.settings.defaultPreset}
        value={isPreset ? preset.id : ""}
        options={[...(isPreset ? [] : [custom]), ...[...BUILT_IN_PRESETS, ...own].map((preset) => ({ value: preset.id, label: pictureText.preset(preset).name }))]}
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
