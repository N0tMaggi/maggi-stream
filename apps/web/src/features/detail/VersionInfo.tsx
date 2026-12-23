import type { MediaVersion } from "@maggi-stream/core";
import { formatBitrate, formatContainer, formatSize } from "../../lib/format.ts";
import { Select } from "../../ui/Select.tsx";

interface Props {
  versions: MediaVersion[];
  selected: MediaVersion;
  onSelect(id: string): void;
}

export function VersionInfo({ versions, selected, onSelect }: Props) {
  const { video, audio, subtitles } = selected;
  const rows: [string, string | null][] = [
    ["Resolution", video && `${video.width} × ${video.height}`],
    ["Video codec", video && video.codec.toUpperCase()],
    ["Dynamic range", video && video.range],
    ["Frame rate", video?.frameRate ? `${Number(video.frameRate.toFixed(3))} fps` : null],
    ["Bitrate", selected.bitrate ? formatBitrate(selected.bitrate) : null],
    ["Container", selected.container && formatContainer(selected.container)],
    ["Size", selected.sizeBytes ? formatSize(selected.sizeBytes) : null],
    ["Audio", audio.map((track) => `${track.label} (${track.codec.toUpperCase()})`).join(", ") || null],
    ["Subtitles", subtitles.map((track) => track.label).join(", ") || null],
  ];

  return (
    <section aria-labelledby="file-heading">
      <div className="mb-3 flex items-center justify-between gap-4">
        <h2 id="file-heading" className="text-lg font-semibold tracking-tight">File</h2>
        {versions.length > 1 && (
          <Select
            label="Version"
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
