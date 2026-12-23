import { expect, it } from "vitest";
import { createFakeItems, fakeDetails } from "../../dev/fakeLibrary.ts";
import { DEFAULT_SETTINGS } from "../settings/schema.ts";
import { startRequest } from "./startRequest.ts";

const [first] = createFakeItems();
if (!first) throw new Error("No items");
const item = { ...fakeDetails(first), positionSeconds: 120 };
const defaults = DEFAULT_SETTINGS.playback;

it("resumes and leaves the tracks to the server by default", () => {
  expect(startRequest(item, {}, defaults)).toEqual({ itemId: item.id, startSeconds: 120, versionId: item.versions[0]?.id });
});

it("follows the chosen version, start and language preferences", () => {
  const request = startRequest(item, { versionId: item.versions[1]?.id, startSeconds: 0 }, {
    ...defaults, audioLanguage: "ger", subtitleLanguage: "off", maxBitrate: 8_000_000,
  });
  expect(request).toEqual({
    itemId: item.id, startSeconds: 0, versionId: item.versions[1]?.id, audioIndex: 2, subtitleIndex: null, maxBitrate: 8_000_000,
  });
});
