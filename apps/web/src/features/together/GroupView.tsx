import { useQuery } from "@tanstack/react-query";
import { UserRound } from "lucide-react";
import { useLocale } from "../../i18n/locale.ts";
import { episodeCode } from "../../lib/format.ts";
import type { Together, TogetherGroup, TogetherStatus } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { useMediaQueries } from "../media/queries.ts";
import { peopleIn } from "./people.ts";

/** The group this app is in: who is there, what runs, and what can be done. */
export function GroupView({ together, status, group }: { together: Together; status: TogetherStatus; group: TogetherGroup }) {
  const { t } = useLocale();
  const { itemId, state, connected, following } = status;
  const item = useQuery({ ...useMediaQueries().item(itemId ?? ""), enabled: itemId !== null }).data;
  const isOutside = connected && itemId !== null && !following;

  return (
    <div className="grid grid-cols-1 gap-4">
      <div>
        <h3 dir="auto" title={group.name} className="line-clamp-2 font-semibold wrap-anywhere">{group.name}</h3>
        {item && (
          <p className="mt-0.5 line-clamp-2 text-sm wrap-anywhere">
            {item.kind === "episode" ? `${item.seriesTitle ?? ""} ${episodeCode(item, t)} ${item.title}` : item.title}
          </p>
        )}
        <div role="status" className="mt-0.5 text-sm text-muted">
          <p>{connected ? t.together.states[state] : t.together.notConnected}</p>
          {isOutside && <p>{t.together.notFollowing}</p>}
        </div>
      </div>
      <section aria-label={t.together.participants}>
        <h4 className="mb-1 text-xs font-medium text-muted">{t.together.participants}</h4>
        <ul className="grid max-h-48 grid-cols-1 gap-1 overflow-y-auto text-sm">
          {peopleIn(group).map(({ name, devices }) => (
            <li key={name} className="flex min-h-7 items-center gap-2">
              <UserRound aria-hidden className="size-4 shrink-0 text-muted" />
              <span dir="auto" title={name} className="truncate">{name}</span>
              {devices > 1 && <span className="shrink-0 text-xs text-muted">{t.together.devices(devices)}</span>}
            </li>
          ))}
        </ul>
      </section>
      <div className="flex flex-wrap justify-end gap-2">
        <Button onClick={() => together.leave()}>{t.together.leave}</Button>
        {connected && following && state === "waiting" && (
          <Button variant="primary" onClick={() => together.request({ type: "play" })}>{t.together.startAnyway}</Button>
        )}
        {isOutside && <Button variant="primary" onClick={() => together.request({ type: "follow" })}>{t.together.follow}</Button>}
      </div>
    </div>
  );
}
