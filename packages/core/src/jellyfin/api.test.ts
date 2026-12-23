import { describe, expect, it } from "vitest";
import { JellyfinApi, mpvDeviceProfile } from "../index.ts";
import type { PlaybackRequest, Query, RequestOptions, Transport } from "../index.ts";
import type { MediaSourceDto, PlaybackInfoDto } from "./dto.ts";

const ITEM = "01234567-89ab-cdef-0123-456789abcdef";
const SOURCE = "0123456789abcdef0123456789abcdef";

interface Call { method: string; path: string; options?: RequestOptions }

function setup(answer: unknown = {}) {
  const calls: Call[] = [];
  const transport: Transport = {
    request: <T>(method: string, path: string, options?: RequestOptions) => {
      calls.push({ method, path, options });
      return Promise.resolve(answer as T);
    },
    url: (path: string, query: Query = {}) => {
      const defined = Object.entries(query).filter(([, value]) => value !== undefined).map(([name, value]) => [name, String(value)]);
      return `/x${path}?${new URLSearchParams(Object.fromEntries(defined) as Record<string, string>)}`;
    },
    session: () => Promise.resolve({ id: "u", name: "demo", avatarTag: null, canManageSubtitles: false }),
    login: () => Promise.resolve({ id: "u", name: "demo", avatarTag: "t", canManageSubtitles: true }),
    logout: () => Promise.resolve(),
  };
  return { api: new JellyfinApi(transport, mpvDeviceProfile()), calls };
}

const play = (source: MediaSourceDto, request: Partial<PlaybackRequest> = {}, info: PlaybackInfoDto = {}) => {
  const { api, calls } = setup({ PlaySessionId: "ps", MediaSources: [{ Id: SOURCE, ...source }], ...info });
  return { calls, result: api.playback({ itemId: ITEM, ...request }) };
};

describe("playback", () => {
  it("plays the original file directly", async () => {
    const source = await play({ SupportsDirectPlay: true, ETag: "tag", RunTimeTicks: 600_000_000, DefaultAudioStreamIndex: 1 }, { startSeconds: 12 }).result;
    expect(source).toMatchObject({
      method: "direct", protocol: "file", startSeconds: 12, durationSeconds: 60, audioIndex: 1, subtitleIndex: null,
      url: `/x/Videos/${ITEM}/stream?Static=true&MediaSourceId=${SOURCE}&Tag=tag`,
    });
  });

  it.each([
    ["ContainerNotSupported,AudioCodecNotSupported", "remux"],
    ["SecondaryAudioNotSupported", "remux"],
    ["ContainerBitrateExceedsLimit", "transcode"],
    ["AudioCodecNotSupported,VideoCodecNotSupported", "transcode"],
    ["SubtitleCodecNotSupported", "transcode"],
  ])("reports %s as %s and removes the token", async (reasons, method) => {
    const url = `/videos/${ITEM}/master.m3u8?&ApiKey=secret&AudioStreamIndex=2&api_key=secret&TranscodeReasons=${reasons}`;
    const source = await play({ TranscodingUrl: url }).result;
    expect(source).toMatchObject({ method, protocol: "hls" });
    expect(source.url).toContain("AudioStreamIndex=2");
    expect(source.url).not.toMatch(/secret|api_?key/i);
  });

  it("sends limits, start position and the source that track indexes refer to", () => {
    const body = (request: Partial<PlaybackRequest>) => play({ SupportsDirectPlay: true }, request).calls[0]?.options?.body;
    expect(body({ audioIndex: 2, maxBitrate: 4_000_000, startSeconds: 1.5 })).toMatchObject({
      MediaSourceId: SOURCE, AudioStreamIndex: 2, MaxStreamingBitrate: 4_000_000, StartTimeTicks: 15_000_000,
    });
    expect(body({ subtitleIndex: null, versionId: "v" })).toMatchObject({ MediaSourceId: "v", SubtitleStreamIndex: -1 });
    expect(body({})).toMatchObject({ MediaSourceId: undefined, AudioStreamIndex: undefined, SubtitleStreamIndex: undefined });
  });

  it("offers WebVTT for the selected text track only", async () => {
    const source: MediaSourceDto = {
      SupportsDirectPlay: true, DefaultSubtitleStreamIndex: 3, MediaStreams: [
        { Index: 3, Type: "Subtitle", DeliveryMethod: "External", DeliveryUrl: "/Videos/a/b/Subtitles/3/0/Stream.vtt?ApiKey=secret" },
        { Index: 4, Type: "Subtitle", DeliveryMethod: "External", DeliveryUrl: "https://elsewhere.test/a.srt", IsExternalUrl: true },
        { Index: 5, Type: "Subtitle", DeliveryMethod: "Encode" },
      ],
    };
    expect(await play(source).result).toMatchObject({ subtitleIndex: 3, subtitleUrl: "/x/Videos/a/b/Subtitles/3/0/Stream.vtt?" });
    expect((await play(source, { subtitleIndex: 4 }).result).subtitleUrl).toBe(`/x/Videos/${ITEM}/${SOURCE}/Subtitles/4/0/Stream.vtt?`);
    expect(await play(source, { subtitleIndex: 5 }).result).toMatchObject({ subtitleIndex: 5, subtitleUrl: null });
    expect(await play(source, { subtitleIndex: null }).result).toMatchObject({ subtitleIndex: null, subtitleUrl: null });
  });

  it("explains why nothing can be played", async () => {
    await expect(play({}, {}, { MediaSources: [], ErrorCode: "NoCompatibleStream" }).result).rejects.toMatchObject({ code: "not-found" });
    await expect(play({}, {}, { ErrorCode: "NotAllowed" }).result).rejects.toMatchObject({ code: "forbidden" });
    await expect(play({ SupportsDirectPlay: false }).result).rejects.toMatchObject({ code: "forbidden" });
  });

  it("reports progress in ticks and stops with keepalive", async () => {
    const source = await play({ SupportsDirectPlay: true }).result;
    const { api, calls } = setup();
    const progress = { source, positionSeconds: 2, paused: true, muted: false, volume: 0.456 };
    await api.reportProgress(progress);
    await api.reportStopped(progress);
    expect(calls[0]?.options?.body).toMatchObject({ PositionTicks: 20_000_000, PlayMethod: "DirectPlay", IsPaused: true, VolumeLevel: 46, SubtitleStreamIndex: -1 });
    expect(calls[1]).toMatchObject({ path: "/Sessions/Playing/Stopped", options: { keepalive: true, body: { PlaySessionId: "ps" } } });
  });
});

describe("subtitles from providers", () => {
  const PROVIDER = "f".repeat(32);

  it("puts the best match first and leaves out what cannot be requested", async () => {
    const { api, calls } = setup([
      { Id: `${PROVIDER}_machine`, Name: "Machine", DownloadCount: 900, AiTranslated: true },
      { Id: `${PROVIDER}_forced`, Name: "Forced", DownloadCount: 800, Forced: true },
      { Id: `${PROVIDER}_rare`, Name: " ", ProviderName: "Provider", DownloadCount: 5, CommunityRating: 0 },
      { Id: `${PROVIDER}_popular`, Name: "Popular", DownloadCount: 700, HearingImpaired: true, Format: "srt" },
      { Id: `${PROVIDER}_srt-ger-1`, Name: "Same file", DownloadCount: 1, IsHashMatch: true },
      { Id: `${PROVIDER}_../../System/Restart`, Name: "Bad" },
      { Id: null, Name: "No id" },
    ]);
    const found = await api.searchSubtitles(ITEM, "ger");
    expect(calls[0]).toMatchObject({ method: "GET", path: `/Items/${ITEM}/RemoteSearch/Subtitles/ger` });
    expect(found.map(({ name }) => name)).toEqual(["Same file", "Popular", "Provider", "Forced", "Machine"]);
    expect(found[1]).toMatchObject({ format: "srt", downloads: 700, isHearingImpaired: true, isHashMatch: false });
    expect(found[2]).toMatchObject({ rating: null, provider: "Provider" });
  });

  it("asks the server to download one", async () => {
    const { api, calls } = setup();
    await api.downloadSubtitle(ITEM, `${PROVIDER}_srt-ger-1-sdh`);
    expect(calls[0]).toMatchObject({ method: "POST", path: `/Items/${ITEM}/RemoteSearch/Subtitles/${PROVIDER}_srt-ger-1-sdh` });
  });
});

describe("library", () => {
  it("translates queries", async () => {
    const { api, calls } = setup({ Items: [{ Id: "a", Type: "Movie" }], TotalRecordCount: 40 });
    const page = await api.items({ libraryId: "lib", kinds: ["movie", "collection"], genre: "Crime", unplayed: true, sort: "added", descending: true, offset: 20, limit: 1 });
    expect(page.total).toBe(40);
    expect(calls[0]?.options?.query).toMatchObject({
      ParentId: "lib", IncludeItemTypes: "Movie,BoxSet", Genres: "Crime", IsPlayed: false, SortBy: "DateCreated,SortName", SortOrder: "Descending", StartIndex: 20, Limit: 1,
    });
  });

  it("toggles favourites and played marks", async () => {
    const { api, calls } = setup();
    await api.setFavorite("a", true);
    await api.setPlayed("a", false);
    expect(calls.map(({ method, path }) => `${method} ${path}`)).toEqual(["POST /UserFavoriteItems/a", "DELETE /UserPlayedItems/a"]);
  });

  it("builds image addresses", async () => {
    const { api } = setup({ Items: [{ Id: "e", Type: "Episode", ImageTags: { Primary: "still" } }] });
    const [episode] = await api.nextUp();
    expect(api.imageUrl(episode!, "thumb", 320.4)).toBe("/x/Items/e/Images/Primary?Tag=still&MaxWidth=320&Quality=90");
    expect(api.imageUrl(episode!, "poster", 320)).toBeNull();
    expect(await api.session().then((user) => user && api.avatarUrl(user))).toBeNull();
    expect(api.avatarUrl(await api.login("demo", "demo"))).toBe("/x/UserImage?UserId=u");
  });
});
