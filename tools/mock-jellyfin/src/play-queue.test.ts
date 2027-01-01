import { expect, test } from "vitest";
import { PlayQueue } from "./play-queue.ts";

function queueOf(items: string, index = 0) {
  const queue = new PlayQueue();
  queue.replace([...items], index);
  return {
    queue, order: () => queue.entries.map(({ ItemId }) => ItemId).join(""), playing: () => queue.playing?.ItemId ?? "-",
    id: (item: string) => queue.entries.find(({ ItemId }) => ItemId === item)?.PlaylistItemId ?? "",
  };
}

test("steps through the queue and stays at its ends", () => {
  const { queue, playing } = queueOf("abc", 1);
  expect([queue.step(1), playing(), queue.step(1), playing()]).toEqual([true, "c", false, "c"]);
  expect([queue.step(-1), queue.step(-1), playing(), queue.step(-1), playing()]).toEqual([true, true, "a", false, "a"]);
  queue.repeat = "RepeatAll";
  expect([queue.step(-1), playing(), queue.step(1), playing()]).toEqual([true, "c", true, "a"]);
  queue.repeat = "RepeatOne";
  expect([queue.step(1), playing()]).toEqual([true, "a"]);
});

test("keeps the playing title when others move or go", () => {
  const { queue, order, playing, id } = queueOf("abcd", 2);
  expect(queue.move(id("d"), 0)).toBe(true);
  expect([order(), queue.playingIndex]).toEqual(["dabc", 3]);
  expect(queue.move(id("d"), 99)).toBe(true);
  expect(order()).toBe("abcd");
  expect(queue.remove([id("a")])).toBe(false);
  expect([order(), playing(), queue.playingIndex]).toEqual(["bcd", "c", 1]);
  expect(queue.remove([id("c")])).toBe(true);
  expect(playing()).toBe("b");
  expect(queue.remove([id("b")])).toBe(true);
  expect(playing()).toBe("d");
  expect(queue.remove([id("d")])).toBe(true);
  expect([order(), queue.playingIndex]).toEqual(["", -1]);
});

test("adds after the playing title or at the end", () => {
  const { queue, order } = queueOf("ab");
  queue.add(["x"], true);
  queue.add(["y"], false);
  expect(order()).toBe("axby");
});

test("shuffles everything after the playing title and back", () => {
  const { queue, order, playing } = queueOf("abcdefgh", 3);
  queue.setShuffle("Shuffle");
  expect([playing(), queue.playingIndex, [...order()].sort().join("")]).toEqual(["d", 0, "abcdefgh"]);
  queue.setShuffle("Sorted");
  expect([order(), queue.playingIndex]).toEqual(["abcdefgh", 3]);
});

test("clears with or without the playing title", () => {
  const { queue, order, playing } = queueOf("abc", 1);
  queue.clear(false);
  expect([order(), playing()]).toEqual(["b", "b"]);
  queue.clear(true);
  expect([order(), playing()]).toEqual(["", "-"]);
});
