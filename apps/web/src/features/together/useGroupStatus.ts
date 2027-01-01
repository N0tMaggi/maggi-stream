import { useCallback, useSyncExternalStore } from "react";
import type { Together, TogetherStatus } from "../../platform/platform.ts";

export function useGroupStatus(together: Together): TogetherStatus {
  const subscribe = useCallback((listener: () => void) => together.subscribe((event) => {
    if (event.type === "status") listener();
  }), [together]);
  return useSyncExternalStore(subscribe, () => together.getStatus());
}
