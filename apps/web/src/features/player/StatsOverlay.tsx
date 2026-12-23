import type { PlaybackSource, PlayerStats } from "@maggi-stream/core";
import { useEffect, useState } from "react";
import { formatBitrate } from "../../lib/format.ts";
import type { PlaybackController } from "./controller.ts";
import { usePlayback } from "./usePlayer.ts";

const REFRESH_MS = 1000;
const METHOD: Record<PlaybackSource["method"], string> = {
  direct: "Original file", remux: "Repackaged", transcode: "Converted by server",
};

export function StatsOverlay({ controller, picture }: { controller: PlaybackController; picture: string }) {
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
    ["Picture", picture],
    ["Renderer", stats.renderer],
    ["Source", `${stats.sourceWidth} × ${stats.sourceHeight}`],
    ["Output", `${stats.outputWidth} × ${stats.outputHeight}`],
    ["Codec", video && `${video.codec.toUpperCase()} ${video.range}`],
    ["Bitrate", source?.version.bitrate ? formatBitrate(source.version.bitrate) : null],
    ["Delivery", source && METHOD[source.method]],
    ["Frame time", stats.frameTimeMs !== null ? `${stats.frameTimeMs.toFixed(1)} ms` : null],
    ["Dropped", `${stats.droppedFrames} of ${stats.totalFrames}`],
    ["A/V offset", stats.avSyncMs !== null ? `${stats.avSyncMs.toFixed(0)} ms` : null],
  ];
  return (
    <dl aria-label="Statistics" className="pointer-events-none absolute top-18 left-4 z-10 grid grid-cols-[auto_auto] gap-x-5 gap-y-1 rounded-lg border border-line bg-bg/85 p-3 font-mono text-xs">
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
