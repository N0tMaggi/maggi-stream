import type { Person } from "@maggi-stream/core";
import { UserRound } from "lucide-react";
import { useState } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { useApi } from "../../platform/platform.ts";

export function People({ people }: { people: Person[] }) {
  const { t } = useLocale();
  return (
    <section aria-labelledby="people-heading">
      <h2 id="people-heading" className="mb-3 text-lg font-semibold tracking-tight">{t.detail.people}</h2>
      <ul className="grid grid-cols-[repeat(auto-fill,minmax(210px,1fr))] gap-x-6 gap-y-4">
        {people.slice(0, 18).map((person) => (
          <li key={`${person.id}-${person.role ?? ""}`} className="flex min-w-0 items-center gap-3">
            <Portrait person={person} />
            <div className="min-w-0">
              <p className="truncate text-sm font-medium">{person.name}</p>
              {person.role && <p className="truncate text-xs text-muted">{person.role}</p>}
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Portrait({ person }: { person: Person }) {
  const url = useApi().personImageUrl(person, 120);
  const [failed, setFailed] = useState(false);
  if (!url || failed) {
    return <span className="grid size-12 shrink-0 place-items-center rounded-full bg-surface text-muted"><UserRound aria-hidden className="size-5" /></span>;
  }
  return <img src={url} alt="" loading="lazy" onError={() => setFailed(true)} className="size-12 shrink-0 rounded-full object-cover" />;
}
