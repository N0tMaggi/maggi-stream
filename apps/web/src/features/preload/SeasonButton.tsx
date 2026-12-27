import { Download, Trash2 } from "lucide-react";
import { useLocale } from "../../i18n/locale.ts";
import type { Preload, PreloadStatus } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { usePreloadAction } from "./usePreload.ts";

interface Props {
  preload: Preload;
  status: PreloadStatus;
  seriesId: string;
  seasonId: string;
}

/** Loads a whole season, for example over night, and removes it again. */
export function SeasonButton({ preload, status, seriesId, seasonId }: Props) {
  const { t } = useLocale();
  const { mutate, isPending } = usePreloadAction();
  const films = status.films.filter((film) => film.seasonId === seasonId && film.keep);
  const planned = status.seasons.includes(seasonId);
  if (!films.length && !planned) {
    return (
      <Button disabled={isPending} onClick={() => mutate(() => preload.loadSeason(seriesId, seasonId))}>
        <Download aria-hidden />{t.preload.season}
      </Button>
    );
  }
  const done = films.filter((film) => film.done).length;
  const problem = done < films.length || planned ? status.problem : null;
  return (
    <>
      <p role="status" className="text-sm text-muted">
        {problem ? t.preload.problems[problem] : films.length ? t.preload.loaded(done, films.length) : t.preload.starting}
      </p>
      <Button disabled={isPending} onClick={() => mutate(() => preload.removeSeason(seasonId))}>
        <Trash2 aria-hidden />{t.preload.removeSeason}
      </Button>
    </>
  );
}
