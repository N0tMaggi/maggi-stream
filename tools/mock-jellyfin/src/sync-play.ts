import type { Clock } from "./clock.ts";
import { Group } from "./group.ts";
import type { GroupContext, GroupRequest, Member } from "./group.ts";
import { findItem, secondsOf } from "./library.ts";
import { NO_ID } from "./play-queue.ts";
import type { Session, Sessions } from "./sessions.ts";
import type { Settings } from "./settings.ts";
import { canSee, USERS } from "./users.ts";

const TICKS_PER_SECOND = 10_000_000;
const CHECK_MS = 1000;

const memberOf = ({ id, user }: Session): Member => ({ sessionId: id, userId: user.Id, userName: user.Name });

/** All groups, and who is in which. */
export class SyncPlay {
  readonly #sessions: Sessions;
  readonly #context: GroupContext;
  readonly #groups = new Map<string, Group>();
  readonly #memberships = new Map<string, { group: Group; userId: string }>();

  constructor(clock: Clock, settings: Settings, sessions: Sessions) {
    this.#sessions = sessions;
    this.#context = {
      clock,
      rules: () => settings.rules,
      waitMs: () => (settings.rules.endsWaiting ? settings.values.groupWaitSeconds * 1000 : 0),
      runTimeTicks: (itemId) => {
        const item = findItem(itemId);
        return item ? secondsOf(item) * TICKS_PER_SECOND : 0;
      },
      canSee: (userId, itemId) => {
        const user = USERS.find(({ Id }) => Id === userId);
        const item = findItem(itemId);
        return user !== undefined && item !== undefined && canSee(user, item);
      },
      send: (sessionId, type, data) => sessions.send(sessionId, type, data),
    };
    sessions.onEnded = (session) => {
      if (this.#memberships.has(session.id)) this.leave(session);
    };
    setInterval(() => this.#groups.forEach((group) => group.checkDeadline()), CHECK_MS).unref();
  }

  /** True if any device of the user is in a group. */
  isActive(userId: string): boolean {
    return [...this.#memberships.values()].some((membership) => membership.userId === userId);
  }

  create(session: Session, name: string): Group {
    if (this.#memberships.has(session.id)) this.leave(session);
    const group = new Group(name, this.#context);
    this.#groups.set(group.id, group);
    this.#memberships.set(session.id, { group, userId: session.user.Id });
    group.create(memberOf(session), session.nowPlaying);
    return group;
  }

  join(session: Session, groupId: string): void {
    const group = this.#groups.get(groupId);
    if (!group) return this.#refuse(session, "GroupDoesNotExist");
    if (!group.canBeSeenBy(session.user.Id)) return this.#refuse(session, "LibraryAccessDenied", group.id);
    const current = this.#memberships.get(session.id)?.group;
    if (current && current !== group) this.leave(session);
    this.#memberships.set(session.id, { group, userId: session.user.Id });
    group.join(memberOf(session));
  }

  leave(session: Session): void {
    const group = this.#memberships.get(session.id)?.group;
    if (!group) return this.#refuse(session, "NotInGroup");
    this.#memberships.delete(session.id);
    group.leave(memberOf(session));
    if (group.isEmpty) this.#groups.delete(group.id);
  }

  /** The groups whose whole queue this user may see. */
  list(session: Session): Group[] {
    return [...this.#groups.values()].filter((group) => group.canBeSeenBy(session.user.Id));
  }

  handle(session: Session, request: GroupRequest): void {
    const group = this.#memberships.get(session.id)?.group;
    if (group) group.handle(session.id, request);
    else this.#refuse(session, "NotInGroup");
  }

  details() {
    return [...this.#groups.values()].map((group) => group.details());
  }

  /** The request itself succeeds, only a message tells that it did not work. */
  #refuse(session: Session, type: string, groupId = NO_ID): void {
    this.#sessions.send(session.id, "SyncPlayGroupUpdate", { GroupId: groupId, Type: type, Data: "" });
  }
}
