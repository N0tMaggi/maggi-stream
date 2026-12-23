import { createHash } from "node:crypto";

/** Stable Jellyfin style id, so that links survive a restart. */
export const idOf = (key: string): string => createHash("md5").update(key).digest("hex");
