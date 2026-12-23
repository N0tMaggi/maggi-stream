import { expect, it } from "vitest";
import { cueTop } from "./subtitles.ts";

it("places cues by percentage or line number", () => {
  expect(cueTop({ line: "auto", snapToLines: true })).toBeNull();
  expect(cueTop({ line: 5, snapToLines: false })).toBe(5);
  expect(cueTop({ line: 0, snapToLines: true })).toBe(4);
  expect(cueTop({ line: -1, snapToLines: true })).toBeNull();
});
