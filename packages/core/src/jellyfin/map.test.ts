import { describe, expect, it } from "vitest";
import { toLibrary, toMediaItem, toMediaItemDetails } from "./map.ts";

describe("toMediaItem", () => {
  it("converts ticks and derives the progress", () => {
    expect(toMediaItem({
      Id: "m", Name: "Umber", Type: "Movie", RunTimeTicks: 72_000_000_000, ProductionYear: 2009, Overview: "",
      ImageTags: { Primary: "p", Logo: "l" }, BackdropImageTags: ["b", "c"],
      UserData: { PlaybackPositionTicks: 18_000_000_000, IsFavorite: true, Played: false },
    })).toMatchObject({
      kind: "movie", title: "Umber", overview: null, runtimeSeconds: 7200, positionSeconds: 1800, progress: 0.25, favorite: true,
      images: { poster: { itemId: "m", tag: "p" }, backdrop: { itemId: "m", tag: "b" }, logo: { itemId: "m", tag: "l" } },
    });
  });

  it("uses the still of an episode as thumb and the series for the rest", () => {
    const item = toMediaItem({
      Id: "e", Type: "Episode", IndexNumber: 3, ParentIndexNumber: 2, SeriesId: "s", SeriesName: "The Relay", SeasonId: "s2",
      ImageTags: { Primary: "still" }, SeriesPrimaryImageTag: "sp", ParentBackdropItemId: "s", ParentBackdropImageTags: ["sb"],
    });
    expect(item).toMatchObject({ seasonNumber: 2, episodeNumber: 3, seasonId: "s2", seriesTitle: "The Relay" });
    expect(item.images).toEqual({
      poster: { itemId: "s", tag: "sp" }, thumb: { itemId: "e", tag: "still" }, backdrop: { itemId: "s", tag: "sb" },
    });
  });

  it("numbers seasons by their own index", () => {
    expect(toMediaItem({ Id: "x", Type: "Season", IndexNumber: 2, UserData: { UnplayedItemCount: 4 } }))
      .toMatchObject({ kind: "season", seasonId: "x", seasonNumber: 2, episodeNumber: null, unplayedCount: 4 });
  });

  it("survives an almost empty item", () => {
    expect(toMediaItem({ Id: "x", Type: "SomethingNew" })).toMatchObject({ kind: "other", title: "", progress: 0, images: {} });
  });
});

it("splits media streams into tracks", () => {
  const { versions, people, tagline } = toMediaItemDetails({
    Id: "m", Type: "Movie", Taglines: [], People: [{ Id: "1", Name: "Ilva Marsk", Role: "" }, { Name: "No id" }],
    MediaSources: [{
      Id: "m", Name: "1080p", Bitrate: 5, MediaStreams: [
        { Index: 0, Type: "Video", Codec: "hevc", Width: 1920, Height: 1080, VideoRange: "HDR", RealFrameRate: 24 },
        { Index: 1, Type: "Audio", Codec: "ac3", Channels: 6, IsDefault: true, DisplayTitle: "English 5.1" },
        { Index: 2, Type: "Subtitle", Codec: "PGSSUB", IsTextSubtitleStream: false, Language: "ger" },
        { Index: 3, Type: "EmbeddedImage", Codec: "mjpeg" },
      ],
    }],
  });
  expect(tagline).toBeNull();
  expect(people).toEqual([{ id: "1", name: "Ilva Marsk", role: null, imageTag: null }]);
  expect(versions[0]).toMatchObject({
    video: { codec: "hevc", range: "HDR", frameRate: 24 },
    audio: [{ index: 1, label: "English 5.1", channels: 6 }], subtitles: [{ index: 2, label: "", language: "ger", isText: false }],
  });
});

it.each([["movies", "movies"], ["tvshows", "series"], [null, "mixed"], ["music", undefined], ["livetv", undefined]])(
  "maps a library of type %s to %s", (CollectionType, kind) => {
    expect(toLibrary({ Id: "l", Name: "L", CollectionType })?.kind).toBe(kind);
  });
