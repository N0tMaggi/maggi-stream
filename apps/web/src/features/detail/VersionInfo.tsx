import type { MediaVersion } from "@maggi-stream/core";
import { useLocale } from "../../i18n/locale.ts";
import { trackLabel } from "../../i18n/tracks.ts";
import { formatContainer } from "../../lib/format.ts";
import { Select } from "../../ui/Select.tsx";

interface Props {
  versions: MediaVersion[];
  selected: MediaVersion;
  onSelect(id: string): void;
}

export function VersionInfo({ versions, selected, onSelect }: Props) {
  const locale = useLocale();
  const { t, format } = locale;
  const { video, audio, subtitles } = selected;
  const rows: [string, string | null][] = [
    [t.detail.resolution, video && `${video.width} × ${video.height}`],
    [t.detail.videoCodec, video && video.codec.toUpperCase()],
    [t.detail.dynamicRange, video && video.range],
    [t.detail.frameRate, video?.frameRate ? t.detail.framesPerSecond(format.number(video.frameRate)) : null],
    [t.detail.bitrate, selected.bitrate ? format.bitrate(selected.bitrate) : null],
    [t.detail.container, selected.container && formatContainer(selected.container)],
    [t.detail.size, selected.sizeBytes ? format.size(selected.sizeBytes) : null],
    [t.detail.audio, audio.map((track) => `${trackLabel(track, locale)} (${track.codec.toUpperCase()})`).join(", ") || null],
    [t.detail.subtitles, subtitles.map((track) => trackLabel(track, locale)).join(", ") || null],
  ];

  return (
    <section aria-labelledby="file-heading">
      <div className="mb-3 flex items-center justify-between gap-4">
        <h2 id="file-heading" className="text-lg font-semibold tracking-tight">{t.detail.file}</h2>
        {versions.length > 1 && (
          <Select
            label={t.detail.version}
            value={selected.id}
            options={versions.map(({ id, name }) => ({ value: id, label: name }))}
            onChange={onSelect}
          />
        )}
      </div>
      <dl className="grid grid-cols-2 gap-x-8 gap-y-4 rounded-xl border border-line bg-surface p-5 lg:grid-cols-4">
        {rows.map(([label, value]) =>
          value && (
            <div key={label} className="min-w-0 last:col-span-full">
              <dt className="text-xs text-muted">{label}</dt>
              <dd className="mt-0.5 text-sm break-words">{value}</dd>
            </div>
          ),
        )}
      </dl>
    </section>
  );
}
