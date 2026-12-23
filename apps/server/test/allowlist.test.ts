import { describe, expect, it } from "vitest";
import { matchRoute } from "../src/proxy/allowlist.ts";
import { cleanQuery, stripCredentials, stripCredentialsFromJson } from "../src/proxy/credentials.ts";
import { ITEM } from "./harness.ts";

describe("matchRoute", () => {
  it.each([
    ["GET", "/UserViews"], ["GET", "/Items"], ["GET", `/Items/${ITEM}`], ["GET", `/Shows/${ITEM}/Episodes`],
    ["POST", `/Items/${ITEM}/PlaybackInfo`], ["DELETE", `/UserFavoriteItems/${ITEM}`],
    ["GET", `/videos/01234567-89ab-cdef-0123-456789abcdef/master.m3u8`], ["GET", `/Videos/${ITEM}/hls1/main/-1.mp4`],
    ["GET", `/Videos/${ITEM}/${ITEM}/Subtitles/2/0/Stream.vtt`], ["HEAD", `/Videos/${ITEM}/stream`],
    ["GET", `/Items/${ITEM}/Images/Primary`],
  ])("allows %s %s", (method, path) => {
    expect(matchRoute(method, path)).toMatchObject({ path });
  });

  it.each([
    "/", "/System/Info", "/Users", "/Users/New", "/Library/Refresh", "/Startup/User", "/Plugins", "/Sessions",
    `/Items/${ITEM}/Download`, `/Items/${ITEM}/File`, `/Videos/${ITEM}/stream.mkv`,
    "/Items/../System/Info", `/Items/${ITEM}/../../System/Info`, "/Items/%2e%2e/System/Info", "/Items/..%2fSystem",
    `/Items%2f${ITEM}`, `/Items%252f${ITEM}`, "/Items\\..\\System", "/Items/%5c..", "//Items", "/Items/", "/Items;/System",
    `/Items/${ITEM}%00`, `/Items/${ITEM}%0a`, "/Items\n", "/%zz", `/Items/${ITEM}/Images/Primary/..`,
  ])("refuses %j", (path) => {
    expect(matchRoute("GET", path)).toBeNull();
  });

  it("refuses other methods on known paths", () => {
    expect(matchRoute("DELETE", `/Items/${ITEM}`)).toBe("method-not-allowed");
    expect(matchRoute("POST", "/Items")).toBe("method-not-allowed");
  });
});

describe("credentials", () => {
  it("drops every spelling of a token from queries", () => {
    const query = cleanQuery("&api_key=1&ApiKey=2&API_KEY=3&api%5fkey=4&X-Emby-Token=5&Token=6&Tag=keep&ParentId=7");
    expect(query.toString()).toBe("Tag=keep&ParentId=7");
  });

  it("cleans playlists and keeps the rest of each URL", () => {
    expect(stripCredentials('main.m3u8?ApiKey=abc&A=1\nx.ts?A=1&api_key=abc&B=2\n#EXT-X-MAP:URI="i.mp4?A=1&ApiKey=abc"'))
      .toBe('main.m3u8?A=1\nx.ts?A=1&B=2\n#EXT-X-MAP:URI="i.mp4?A=1&"');
  });

  it("cleans JSON with escaped ampersands", () => {
    expect(stripCredentialsFromJson(String.raw`{"Url":"/x?A=1\u0026ApiKey=abc\u0026B=2","N":1}`)).toBe('{"Url":"/x?A=1&B=2","N":1}');
  });
});
