import type { PlayerStats, RendererInfo } from "@maggi-stream/core";
import { useEffect, useState } from "react";
import { useLocale, type Locale } from "../../i18n/locale.ts";
import type { PlaybackController } from "./controller.ts";
import { usePlayback } from "./usePlayer.ts";

const REFRESH_MS = 1000;

function rendererText(renderer: RendererInfo, { t, format, pictureText }: Locale): string {
  switch (renderer.kind) {
    case "browser":
      return renderer.problem ? t.stats.browserBecause(t.picture.reasons[renderer.problem]) : t.stats.browser;
    case "webgpu": {
      const { upscaler, size, scale } = renderer;
      const parts = ["WebGPU", pictureText.option("upscaler", upscaler)?.label ?? upscaler];
      if (size) parts.push(t.stats.internalSize(`${size.width} × ${size.height}`));
      if (scale < 1) parts.push(t.stats.reducedTo(format.percent(scale)));
      return parts.join(", ");
    }
    case "mpv":
      return `${renderer.output}, ${renderer.decoder ?? t.stats.softwareDecoding}`;
  }
}

export function StatsOverlay({ controller, picture }: { controller: PlaybackController; picture: string }) {
  const locale = useLocale();
  const { t, format } = locale;
  const [stats, setStats] = useState<PlayerStats | null>(null);
  const source = usePlayback(controller, (snapshot) => snapshot.source);

  useEffect(() => {
    let cancelled = false;
    const refresh = () =>
      controller.backend.stats().then(
        (next) => {
          if (!cancelled) setStats(next);
        },
        () => undefined,
      );
    void refresh();
    const timer = setInterval(refresh, REFRESH_MS);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [controller]);

  if (!stats) return null;
  const video = source?.version.video;
  const rows: [string, string | null | undefined][] = [
    [t.stats.picture, picture],
    [t.stats.renderer, rendererText(stats.renderer, locale)],
    [t.stats.source, `${stats.sourceWidth} × ${stats.sourceHeight}`],
    [t.stats.output, `${stats.outputWidth} × ${stats.outputHeight}`],
    [t.stats.codec, video && `${video.codec.toUpperCase()} ${video.range}`],
    [t.stats.bitrate, source?.version.bitrate ? format.bitrate(source.version.bitrate) : null],
    [t.stats.delivery, source && t.stats.methods[source.method]],
    [t.stats.frameTime, stats.frameTimeMs !== null ? format.milliseconds(stats.frameTimeMs) : null],
    [t.stats.dropped, t.common.of(String(stats.droppedFrames), String(stats.totalFrames))],
    [t.stats.avOffset, stats.avSyncMs !== null ? format.milliseconds(Math.round(stats.avSyncMs)) : null],
  ];
  return (
    <dl aria-label={t.stats.title} className="pointer-events-none absolute top-18 left-4 z-10 grid grid-cols-[auto_auto] gap-x-5 gap-y-1 rounded-lg border border-line bg-bg/85 p-3 font-mono text-xs">
      {rows.map(([label, value]) =>
        value ? (
          <div key={label} className="contents">
            <dt className="text-muted">{label}</dt>
            <dd className="tabular-nums">{value}</dd>
          </div>
        ) : null,
      )}
    </dl>
  );
}
