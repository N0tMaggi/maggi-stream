/** Where the versions of Jellyfin differ for a group. Found by reading and comparing their behaviour. */
export interface Rules {
  /** What the server says about itself. */
  version: string;
  /** `New` answers with the group, and a single group can be asked for. */
  returnsGroup: boolean;
  /** Gives up on members that do not get ready. */
  endsWaiting: boolean;
  /** Corrects a member that says it is playing, but is far off. */
  correctsPlaying: boolean;
  /** The pause before playing goes on is never shorter than the default ping, and pings have a limit. */
  limitsPing: boolean;
  /** A member without sign of life leaves. Before, only a closed connection did that. */
  dropsSilent: boolean;
}

export const VERSIONS = {
  "12.4": { version: "12.4.0", returnsGroup: true, endsWaiting: true, correctsPlaying: true, limitsPing: true, dropsSilent: true },
  "10.11": { version: "10.11.0", returnsGroup: true, endsWaiting: false, correctsPlaying: false, limitsPing: false, dropsSilent: false },
  "10.10": { version: "10.10.7", returnsGroup: false, endsWaiting: false, correctsPlaying: false, limitsPing: false, dropsSilent: false },
} as const satisfies Record<string, Rules>;

export type VersionName = keyof typeof VERSIONS;
