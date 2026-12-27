import { useLocale } from "../../i18n/locale.ts";
import type { Preload } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { Select } from "../../ui/Select.tsx";
import { Row } from "../settings/Row.tsx";
import { PRELOAD_EPISODES, PRELOAD_GIGABYTES } from "../settings/schema.ts";
import { updatePlaybackDefaults, useSettings } from "../settings/store.ts";
import { usePreloadAction, usePreloadStatus } from "./usePreload.ts";

/** How many episodes are loaded early, and the space they take up. */
export function PreloadRows({ preload }: { preload: Preload }) {
  const { t, format } = useLocale();
  const { preloadEpisodes, preloadGigabytes, maxBitrate } = useSettings((settings) => settings.playback);
  const { bytes, problem } = usePreloadStatus(preload);
  const { mutate, isPending } = usePreloadAction();
  const used = bytes > 0 ? t.preload.used(format.size(bytes)) : t.preload.unused;
  return (
    <>
      <Row title={t.preload.next} description={maxBitrate === null ? t.preload.nextHint : t.preload.needsOriginal}>
        <Select
          label={t.preload.next}
          value={String(preloadEpisodes)}
          options={PRELOAD_EPISODES.map((count) => ({ value: String(count), label: count ? t.preload.episodes(count) : t.common.off }))}
          onChange={(value) => updatePlaybackDefaults({ preloadEpisodes: Number(value) })}
        />
      </Row>
      <Row title={t.preload.space} description={problem ? `${used} ${t.preload.problems[problem]}` : used}>
        <div className="flex flex-wrap items-center gap-2">
          {bytes > 0 && <Button disabled={isPending} onClick={() => mutate(() => preload.clear())}>{t.preload.clear}</Button>}
          <Select
            label={t.preload.space}
            value={String(preloadGigabytes)}
            options={PRELOAD_GIGABYTES.map((size) => ({ value: String(size), label: t.settings.upTo(format.size(size * 1024 ** 3)) }))}
            onChange={(value) => updatePlaybackDefaults({ preloadGigabytes: Number(value) })}
          />
        </div>
      </Row>
    </>
  );
}
