import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { TogetherError, type Together, type TogetherGroup, type TogetherProblem } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { Dialog } from "../../ui/Dialog.tsx";
import { Skeleton } from "../../ui/States.tsx";
import { TextField } from "../../ui/TextField.tsx";
import { useUser } from "../auth/session.ts";
import { GroupView } from "./GroupView.tsx";
import { peopleIn } from "./people.ts";
import { useGroupStatus } from "./useGroupStatus.ts";

const groupsKey = ["together", "groups"] as const;
const REFRESH_MS = 5000;
const MAX_NAME = 100;

const problemOf = (error: unknown): TogetherProblem => (error instanceof TogetherError ? error.problem : "unknown");

interface Props {
  together: Together;
  open: boolean;
  onOpenChange(open: boolean): void;
  /** Whether a new group starts with the film in the player. */
  filmOpen?: boolean;
}

/** Everything about watching together, for the player and for the other pages. */
export function TogetherDialog({ together, open, onOpenChange, filmOpen = false }: Props) {
  const { t } = useLocale();
  const status = useGroupStatus(together);
  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={t.together.title} description={t.together.hint}>
      {status.group ? <GroupView together={together} status={status} group={status.group} /> : <Groups together={together} filmOpen={filmOpen} />}
    </Dialog>
  );
}

function Groups({ together, filmOpen }: { together: Together; filmOpen: boolean }) {
  const { t } = useLocale();
  const user = useUser();
  const client = useQueryClient();
  const [name, setName] = useState(() => t.together.defaultName(user.name).slice(0, MAX_NAME));
  const groups = useQuery({
    queryKey: groupsKey,
    queryFn: () => together.groups(),
    networkMode: "always",
    staleTime: 0,
    gcTime: 0,
    retry: false,
    refetchInterval: REFRESH_MS,
  });
  const enter = useMutation({
    mutationFn: (action: () => Promise<void>) => action(),
    onError: () => client.invalidateQueries({ queryKey: groupsKey }),
    networkMode: "always",
  });

  const create = (event: FormEvent) => {
    event.preventDefault();
    enter.mutate(() => together.create(name.trim()));
  };

  return (
    <div className="grid grid-cols-1 gap-5">
      <section aria-label={t.together.groups}>
        <h3 className="mb-2 text-sm font-semibold">{t.together.groups}</h3>
        {groups.isPending && (
          <div role="status" aria-label={t.common.loading}><Skeleton className="h-12 bg-raised!" /></div>
        )}
        {groups.isError && (
          <div role="alert" className="grid justify-items-start gap-3 text-sm">
            <p>{t.together.problems[problemOf(groups.error)]}</p>
            <Button onClick={() => void groups.refetch()}>{t.common.tryAgain}</Button>
          </div>
        )}
        {groups.data?.length === 0 && <p className="text-sm text-muted">{t.together.noGroups}</p>}
        {groups.data && groups.data.length > 0 && (
          <ul className="grid max-h-64 grid-cols-1 gap-1 overflow-y-auto">
            {groups.data.map((group) => (
              <GroupRow key={group.id} group={group} disabled={enter.isPending} onJoin={() => enter.mutate(() => together.join(group.id))} />
            ))}
          </ul>
        )}
      </section>
      <form onSubmit={create} aria-label={t.together.newGroup} className="grid grid-cols-1 gap-3 border-t border-line pt-4">
        <h3 className="text-sm font-semibold">{t.together.newGroup}</h3>
        <TextField label={t.together.name} value={name} onChange={(event) => setName(event.target.value)} maxLength={MAX_NAME} autoComplete="off" required />
        {filmOpen && <p className="text-sm text-muted">{t.together.createHint}</p>}
        <Button type="submit" variant="primary" disabled={!name.trim() || enter.isPending} className="justify-self-end">{t.together.create}</Button>
      </form>
      {/* Without the list, the reason is above already. */}
      {enter.isError && !groups.isError && <p role="alert" className="text-sm text-danger-text">{t.together.problems[problemOf(enter.error)]}</p>}
    </div>
  );
}

function GroupRow({ group, disabled, onJoin }: { group: TogetherGroup; disabled: boolean; onJoin(): void }) {
  const { t } = useLocale();
  const people = peopleIn(group).map(({ name }) => name).join(", ");
  return (
    <li className="flex items-center gap-3 rounded-lg border border-line py-2 pr-2 pl-3">
      <div className="min-w-0 flex-1">
        <p dir="auto" title={group.name} className="truncate text-sm font-medium">{group.name}</p>
        <p dir="auto" title={people} className="truncate text-xs text-muted">{people}</p>
      </div>
      <Button aria-label={t.together.joinGroup(group.name)} disabled={disabled} onClick={onJoin}>{t.together.join}</Button>
    </li>
  );
}
