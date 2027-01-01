import { useLocale } from "../../i18n/locale.ts";
import type { Together } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { useGroupStatus } from "./useGroupStatus.ts";

/**
 * Nobody is brought back to a film they have closed, so every page offers the way back.
 * Part of the shell, so it never appears over the player.
 */
export function FollowNotice({ together }: { together: Together }) {
  const { t } = useLocale();
  const { group, connected, following, itemId } = useGroupStatus(together);
  return (
    <div role="status" className="max-w-full">
      {group && connected && itemId !== null && !following && (
        <div className="w-88 max-w-full rounded-xl border border-border bg-surface p-4">
          <p className="text-sm font-medium">{t.together.notFollowing}</p>
          <div className="mt-3 flex flex-wrap gap-2">
            <Button variant="primary" onClick={() => together.request({ type: "follow" })}>{t.together.follow}</Button>
            <Button onClick={() => together.leave()}>{t.together.leave}</Button>
          </div>
        </div>
      )}
    </div>
  );
}
