import type { ApiError, PlaybackSource, RemoteSubtitle } from "@maggi-stream/core";
import { useQuery } from "@tanstack/react-query";
import { Check, LoaderCircle } from "lucide-react";
import type { ReactNode } from "react";
import { useLocale } from "../../i18n/locale.ts";
import type { Texts } from "../../i18n/en.ts";
import { useApi } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { Dialog } from "../../ui/Dialog.tsx";
import { Select } from "../../ui/Select.tsx";
import { useToast } from "../../ui/Toast.tsx";
import { mediaKey } from "../media/queries.ts";
import type { PlaybackController } from "../player/controller.ts";
import { LANGUAGES } from "../settings/languages.ts";
import { subtitleOwner } from "./newTrack.ts";
import { useSearchLanguage } from "./searchLanguage.ts";
import { useSubtitleDownload } from "./useSubtitleDownload.ts";

interface Props {
  controller: PlaybackController;
  source: PlaybackSource;
  open: boolean;
  onOpenChange(open: boolean): void;
}

/** Searches with the providers installed in Jellyfin. Has to stay mounted while closed, so that a download can finish. */
export function FindSubtitles({ controller, source, open, onOpenChange }: Props) {
  const api = useApi();
  const toast = useToast();
  const { t, format } = useLocale();
  const text = t.findSubtitles;
  const languages = LANGUAGES.map(({ code }) => ({ value: code, label: format.languageName(code) }));
  const [language, setLanguage] = useSearchLanguage();
  const owner = subtitleOwner(source);
  const search = useQuery({
    queryKey: [...mediaKey, "subtitle-search", owner, language],
    queryFn: () => api.searchSubtitles(owner, language),
    enabled: open,
    // Every search counts at the provider.
    retry: false,
    staleTime: 5 * 60_000,
    refetchOnWindowFocus: false,
  });
  const { state, download, keepWaiting } = useSubtitleDownload(controller, (added) => {
    if (added) onOpenChange(false);
    if (added || !open) toast(added ? text.added : text.notAdded);
  });
  const active = state.step === "downloading" || state.step === "waiting" ? state : null;

  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={text.find} description={text.description}>
      <Select label={text.language} value={language} options={languages} onChange={setLanguage} disabled={active !== null} className="w-full" />
      {state.step === "failed" && <Problem message={problemText(state.error, text)} />}
      {state.step === "late" && (
        <Problem message={text.late} action={<Button onClick={keepWaiting}>{text.keepWaiting}</Button>} />
      )}
      {search.isFetching ? (
        <Progress label={text.searching} className="justify-center py-10" />
      ) : search.isError ? (
        <Problem message={problemText(search.error, text)} action={<SearchAgain onClick={search.refetch} />} />
      ) : search.data?.length === 0 ? (
        <Problem title={text.emptyTitle} message={text.empty} action={<SearchAgain onClick={search.refetch} />} />
      ) : (
        <ul aria-label={text.results} className="-mx-2 mt-3 grid max-h-[50dvh] gap-0.5 overflow-y-auto">
          {search.data?.map((subtitle) => (
            <li key={subtitle.id}>
              <button
                type="button"
                disabled={active !== null}
                onClick={() => download({ subtitle, language, source })}
                className="w-full rounded-lg px-2 py-2 text-left enabled:hover:bg-raised disabled:cursor-default"
              >
                <Match subtitle={subtitle} />
                {active?.job.subtitle.id === subtitle.id && <Progress label={text[active.step]} className="mt-1.5" />}
              </button>
            </li>
          ))}
        </ul>
      )}
    </Dialog>
  );
}

function Match({ subtitle }: { subtitle: RemoteSubtitle }) {
  const { t, format } = useLocale();
  const text = t.findSubtitles;
  const facts = [
    subtitle.format?.toUpperCase(),
    subtitle.downloads !== null && text.downloads(format.count(subtitle.downloads), subtitle.downloads === 1),
    subtitle.rating !== null && text.rating(format.rating(subtitle.rating)),
    subtitle.isHearingImpaired && text.hearingImpaired,
    subtitle.isForced && text.forced,
    subtitle.isMachineTranslated && text.machineTranslated,
  ].filter(Boolean);
  return (
    <>
      <span className="block text-sm wrap-anywhere">{subtitle.name}</span>
      <span className="mt-0.5 flex flex-wrap gap-x-3 gap-y-0.5 text-xs text-muted">
        {subtitle.isHashMatch && (
          <span title={text.exactMatchHelp} className="inline-flex items-center gap-1 font-medium text-accent">
            <Check aria-hidden className="size-3.5" />{text.exactMatch}
          </span>
        )}
        {facts.map((fact) => <span key={String(fact)}>{fact}</span>)}
      </span>
    </>
  );
}

function Progress({ label, className }: { label: string; className: string }) {
  return (
    <span role="status" className={`flex items-center gap-2 text-sm text-muted ${className}`}>
      <LoaderCircle aria-hidden className="size-4 shrink-0 animate-spin" />{label}
    </span>
  );
}

function Problem({ title, message, action }: { title?: string; message: string; action?: ReactNode }) {
  return (
    <div role="alert" className="mt-3 grid justify-items-start gap-2 rounded-lg border border-border p-3 text-sm">
      {title && <p className="font-medium">{title}</p>}
      <p className="text-muted">{message}</p>
      {action}
    </div>
  );
}

function SearchAgain({ onClick }: { onClick(): unknown }) {
  const { t } = useLocale();
  return <Button onClick={() => void onClick()}>{t.findSubtitles.searchAgain}</Button>;
}

function problemText(error: unknown, { problems }: Texts["findSubtitles"]): string {
  const code = (error as Partial<ApiError> | null)?.code;
  return (code && code !== "unauthorized" && problems[code]) || problems.unknown;
}
