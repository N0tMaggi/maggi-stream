import { expect, test } from "vitest";
import { Clock, TICKS_PER_MS } from "./clock.ts";
import { Group } from "./group.ts";
import type { GroupRequest } from "./group.ts";
import { VERSIONS } from "./sync-play-versions.ts";
import type { VersionName } from "./sync-play-versions.ts";

const SECOND = 1000 * TICKS_PER_MS;
const FILM = "a".repeat(32), SECOND_FILM = "b".repeat(32), SECRET = "c".repeat(32);

class TestClock extends Clock {
  time = Date.UTC(2027, 0, 1);
  override now(): number {
    return this.time;
  }
  override monotonic(): number {
    return this.time;
  }
}

interface Sent {
  to: string;
  what: string;
  data: Record<string, unknown>;
}

function setUp(version: VersionName = "12.4") {
  const clock = new TestClock();
  const sent: Sent[] = [];
  const group = new Group("Evening", {
    clock, rules: () => VERSIONS[version], waitMs: () => (VERSIONS[version].endsWaiting ? 30_000 : 0), runTimeTicks: () => 3600 * SECOND,
    canSee: (userId, itemId) => itemId !== SECRET || userId === "ann",
    send: (to, type, data) => {
      const message = data as { Command?: string; Type?: string; Data?: unknown };
      sent.push({ to, what: message.Command ?? message.Type ?? type, data: (message.Command ? data : message.Data) as Record<string, unknown> });
    },
  });
  const member = (name: string) => ({ sessionId: name, userId: name, userName: name });
  /** Who got what since the last call. */
  const news = (): string[] => sent.splice(0).map(({ to, what, data }) =>
    `${to}: ${what}${what === "StateUpdate" ? ` ${String(data["State"])} ${String(data["Reason"])}` : what === "PlayQueue" ? ` ${String(data["Reason"])}` : ""}`);
  const ask = (name: string, request: GroupRequest): void => group.handle(name, request);
  const entry = (): string => group.details().Playlist[group.details().PlayingItemIndex]?.PlaylistItemId ?? "";
  const report = (name: string, action: "Ready" | "Buffer", seconds: number, isPlaying = false): void =>
    ask(name, { action, when: clock.time, positionTicks: seconds * SECOND, isPlaying, playlistItemId: entry() });
  group.create(member("ann"), null);
  return { clock, sent, group, member, news, ask, report, entry, state: () => group.info().State };
}

/** Ann and Ben are watching, the film has started at 0 just now. */
function watching(version?: VersionName) {
  const all = setUp(version);
  all.group.join(all.member("ben"));
  all.ask("ann", { action: "Play", itemIds: [FILM, SECOND_FILM], index: 0, positionTicks: 0 });
  all.report("ann", "Ready", 0);
  all.report("ben", "Ready", 0);
  all.clock.time += 1000;
  all.news();
  return all;
}

test("welcomes the first member with nothing to play", () => {
  const { news, state } = setUp();
  expect(news()).toEqual(["ann: GroupJoined", "ann: Stop"]);
  expect(state()).toBe("Idle");
});

test("starts once everybody has loaded, a second later for the slowest connection", () => {
  const { group, member, news, ask, report, state, sent, clock } = setUp();
  group.join(member("ben"));
  expect(news().slice(2)).toEqual(["ben: GroupJoined", "ann: UserJoined", "ben: Stop"]);
  ask("ann", { action: "Play", itemIds: [FILM], index: 0, positionTicks: 5 * SECOND });
  expect(news()).toEqual(["ann: PlayQueue NewPlaylist", "ben: PlayQueue NewPlaylist"]);
  expect(state()).toBe("Waiting");
  report("ann", "Ready", 5);
  expect(news()).toEqual(["ann: Pause"]);
  ask("ben", { action: "Ping", pingMs: 800 });
  report("ben", "Ready", 5);
  const [command] = sent;
  expect(Date.parse(String(command?.data["When"])) - clock.time).toBe(1600);
  expect(command?.data["PositionTicks"]).toBe(5 * SECOND);
  expect(news()).toEqual(["ann: Unpause", "ben: Unpause", "ann: StateUpdate Playing Ready", "ben: StateUpdate Playing Ready"]);
  expect(state()).toBe("Playing");
});

test("pauses where the film is, and does not go back if it has not started yet", () => {
  const { ask, group, news, clock, state } = watching();
  // The start was one second after the last report, twice the ping of 500 ms.
  clock.time += 2500;
  ask("ben", { action: "Pause" });
  expect(group.details().PositionTicks).toBe(2.5 * SECOND);
  expect(news()).toEqual(["ann: Pause", "ben: Pause", "ann: StateUpdate Paused Pause", "ben: StateUpdate Paused Pause"]);
  ask("ben", { action: "Pause" });
  expect(news()).toEqual(["ben: Pause"]);
  ask("ann", { action: "Unpause" });
  ask("ann", { action: "Pause" });
  expect(group.details().PositionTicks).toBe(2.5 * SECOND);
  expect(state()).toBe("Paused");
});

test("waits for everybody after a jump and corrects who is more than half a second off", () => {
  const { ask, report, news, state } = watching();
  ask("ann", { action: "Seek", positionTicks: 60 * SECOND });
  expect(news()).toEqual(["ann: Seek", "ben: Seek", "ann: StateUpdate Waiting Seek", "ben: StateUpdate Waiting Seek"]);
  report("ann", "Ready", 60.5);
  expect(news()).toEqual(["ann: Pause"]);
  report("ben", "Ready", 59.49);
  expect(news()).toEqual(["ben: Seek", "ann: StateUpdate Waiting Ready", "ben: StateUpdate Waiting Ready"]);
  report("ben", "Ready", 59.5);
  expect(state()).toBe("Playing");
});

test("does not jump behind the end", () => {
  const { ask, group } = watching();
  ask("ann", { action: "Seek", positionTicks: 9999 * SECOND });
  expect(group.details().PositionTicks).toBe(3600 * SECOND);
});

test("pauses the others while somebody is loading and can start without them", () => {
  const { ask, report, news, state, clock } = watching();
  clock.time += 4000;
  report("ben", "Buffer", 4);
  expect(news()).toEqual(["ann: Pause", "ann: StateUpdate Waiting Buffer", "ben: StateUpdate Waiting Buffer"]);
  ask("ann", { action: "Unpause" });
  expect(news()).toEqual(["ann: Unpause", "ben: Unpause", "ann: StateUpdate Playing Unpause", "ben: StateUpdate Playing Unpause"]);
  // Who is late does not stop the others again.
  report("ben", "Buffer", 4);
  expect(news()).toEqual([]);
  report("ben", "Ready", 4);
  expect(news()).toEqual(["ben: Unpause"]);
  expect(state()).toBe("Playing");
});

test("remembers a pause during the wait, and plays again if somebody asks for it", () => {
  const { ask, report, state, news } = watching();
  ask("ann", { action: "Seek", positionTicks: 60 * SECOND });
  ask("ann", { action: "Pause" });
  ask("ann", { action: "Unpause" });
  expect(state()).toBe("Waiting");
  ask("ann", { action: "Pause" });
  report("ann", "Ready", 60);
  news();
  report("ben", "Ready", 60);
  expect(news()).toEqual(["ann: Pause", "ben: Pause", "ann: StateUpdate Paused Pause", "ben: StateUpdate Paused Pause"]);
  expect(state()).toBe("Paused");
});

test("stops the film for somebody who joins late, and goes on with them", () => {
  const { group, member, news, report, state, clock, sent } = watching();
  clock.time += 10_000;
  group.join(member("cleo"));
  const queue = sent.find(({ what }) => what === "PlayQueue");
  expect(queue?.data).toMatchObject({ StartPositionTicks: 10 * SECOND, IsPlaying: false, PlayingItemIndex: 0 });
  expect(news()).toEqual(["cleo: GroupJoined", "ann: UserJoined", "ben: UserJoined", "cleo: PlayQueue NewPlaylist", "ann: Pause", "ben: Pause"]);
  report("cleo", "Ready", 10);
  expect(state()).toBe("Playing");
});

test("goes on when the one everybody waits for leaves, or wants nobody to wait", () => {
  const first = watching();
  first.report("ben", "Buffer", 0);
  first.news();
  first.group.leave(first.member("ben"));
  expect(first.news()).toEqual([
    "ann: Unpause", "ben: Unpause", "ann: StateUpdate Playing Unpause", "ben: StateUpdate Playing Unpause", "ben: GroupLeft", "ann: UserLeft",
  ]);
  const second = watching();
  second.report("ben", "Buffer", 0);
  second.ask("ben", { action: "IgnoreWait", ignoresWait: true });
  expect(second.state()).toBe("Playing");
  second.ask("ann", { action: "Seek", positionTicks: 0 });
  second.report("ann", "Ready", 0);
  expect(second.state()).toBe("Playing");
});

test("gives up after 30 seconds, but only in new versions", () => {
  const { ask, group, clock, state } = watching();
  ask("ann", { action: "Seek", positionTicks: 0 });
  clock.time += 29_999;
  group.checkDeadline();
  expect(state()).toBe("Waiting");
  clock.time += 1;
  group.checkDeadline();
  expect(state()).toBe("Playing");

  const old = watching("10.10");
  old.ask("ann", { action: "Seek", positionTicks: 0 });
  old.clock.time += 600_000;
  old.group.checkDeadline();
  expect(old.state()).toBe("Waiting");
});

test("lets somebody catch up who is playing, if nobody has jumped", () => {
  const { report, news, clock, state } = watching();
  clock.time += 10_000;
  report("ben", "Buffer", 5);
  news();
  report("ben", "Ready", 5, true);
  expect(news()).toEqual(["ann: Unpause", "ann: StateUpdate Playing Ready", "ben: StateUpdate Playing Ready"]);
  expect(state()).toBe("Playing");
});

test("plays the next title once, even if two members ask for it", () => {
  const { ask, entry, group, news, state, report } = watching();
  const first = entry();
  ask("ann", { action: "NextItem", playlistItemId: first });
  ask("ben", { action: "NextItem", playlistItemId: first });
  expect(news()).toEqual(["ann: PlayQueue NextItem", "ben: PlayQueue NextItem"]);
  expect(group.details().PlayingItemIndex).toBe(1);
  report("ann", "Ready", 0);
  report("ben", "Ready", 0);
  expect(state()).toBe("Playing");
  news();
  // As in Jellyfin: too late, and now the group waits without telling anybody.
  ask("ben", { action: "NextItem", playlistItemId: first });
  expect(news()).toEqual([]);
  expect(state()).toBe("Waiting");
});

test("says nothing if a title cannot be played by all", () => {
  const { ask, news, state, group } = watching();
  ask("ann", { action: "Play", itemIds: [SECRET], index: 0, positionTicks: 0 });
  ask("ann", { action: "Queue", itemIds: [SECRET], isNext: false });
  ask("ann", { action: "Play", itemIds: [FILM], index: 1, positionTicks: 0 });
  expect(news()).toEqual([]);
  expect(state()).toBe("Playing");
  expect(group.details().Playlist).toHaveLength(2);
});

test("sends the right title to somebody who reports another one", () => {
  const { ask, news, clock } = watching();
  ask("ben", { action: "Ready", when: clock.time, positionTicks: 0, isPlaying: false, playlistItemId: "0".repeat(32) });
  expect(news()).toEqual(["ben: Unpause"]);
  ask("ann", { action: "Seek", positionTicks: 0 });
  news();
  ask("ben", { action: "Ready", when: clock.time, positionTicks: 0, isPlaying: false, playlistItemId: "0".repeat(32) });
  expect(news()).toEqual(["ben: PlayQueue SetCurrentItem"]);
});

test("stops for all and starts again from the beginning", () => {
  const { ask, news, state, group } = watching();
  ask("ann", { action: "Stop" });
  expect(news()).toEqual(["ann: Stop", "ben: Stop"]);
  expect(state()).toBe("Idle");
  ask("ben", { action: "Unpause" });
  expect(news()).toEqual(["ann: PlayQueue NewPlaylist", "ben: PlayQueue NewPlaylist"]);
  expect(group.details().PositionTicks).toBe(0);
});

test("takes the film along that the first member is watching already", () => {
  const { group, member, sent, report, state } = setUp();
  group.leave(member("ann"));
  sent.length = 0;
  const other = setUp().group;
  expect(other.info().State).toBe("Idle");
  group.create(member("ann"), { itemId: FILM, queue: [SECOND_FILM, FILM], positionTicks: 7 * SECOND, isPaused: false });
  expect(sent.map(({ what }) => what)).toEqual(["GroupJoined", "PlayQueue"]);
  expect(sent[1]?.data).toMatchObject({ PlayingItemIndex: 1, StartPositionTicks: 7 * SECOND });
  report("ann", "Ready", 7);
  expect(state()).toBe("Playing");
});

test("counts a user with two devices once", () => {
  const { group } = setUp();
  group.join({ sessionId: "tablet", userId: "ann", userName: "ann" });
  expect(group.info().Participants).toEqual(["ann"]);
  expect(group.details().Members).toHaveLength(2);
});
