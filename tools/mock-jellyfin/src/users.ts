import { IMAGE_TAG } from "./dto.ts";
import { idOf } from "./ids.ts";
import { MOVIES } from "./library.ts";
import type { Item } from "./library.ts";

type SyncPlayAccess = "CreateAndJoinGroups" | "JoinGroups" | "None";

interface Rights {
  subtitles?: boolean;
  syncPlay?: SyncPlayAccess;
  /** The libraries this user can see, all without it. */
  folders?: string[];
}

const user = (name: string, { subtitles = false, syncPlay = "CreateAndJoinGroups", folders }: Rights) => ({
  Id: idOf(`user:${name}`), Name: name, ServerId: "mock", HasPassword: true, PrimaryImageTag: IMAGE_TAG,
  Policy: {
    IsAdministrator: false, EnableSubtitleManagement: subtitles, SyncPlayAccess: syncPlay, EnableAllFolders: !folders, EnabledFolders: folders ?? [],
  },
});
export type User = ReturnType<typeof user>;

/** The password is the name. */
export const USERS: readonly User[] = [
  user("demo", { subtitles: true }),
  // May not manage subtitles, which is the default in Jellyfin.
  user("guest", {}),
  // May not watch together with others.
  user("solo", { syncPlay: "None" }),
  // May join groups, but not create them, and sees no shows.
  user("kid", { syncPlay: "JoinGroups", folders: [MOVIES] }),
];

export const canSee = ({ Policy }: User, item: Item): boolean => Policy.EnableAllFolders || Policy.EnabledFolders.includes(item.libraryId);
