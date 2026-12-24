import { describe, expect, it } from "vitest";
import { browserDeviceProfile, mpvDeviceProfile } from "./device-profile.ts";

const probe = (pattern: RegExp, extra = {}) => browserDeviceProfile({
  canPlayType: (type) => (pattern.test(type) ? "probably" : ""),
  isTypeSupported: (type) => pattern.test(type),
  hdr: false, maxAudioChannels: 2, ...extra,
});

describe("browserDeviceProfile", () => {
  it("lists only what the browser can decode", () => {
    const profile = probe(/avc1|mp4a|flac/);
    expect(profile.DirectPlayProfiles).toEqual([{ Type: "Video", Container: "mp4,m4v", VideoCodec: "h264", AudioCodec: "aac,flac" }]);
    expect(profile.TranscodingProfiles[0]).toMatchObject({ Protocol: "hls", VideoCodec: "h264", AudioCodec: "aac,flac" });
    expect(profile.SubtitleProfiles).toEqual([{ Format: "vtt", Method: "External" }]);
  });

  it("never sends an empty codec list, which would allow everything", () => {
    expect(probe(/avc1/).DirectPlayProfiles).toEqual([]);
    expect(probe(/nothing/).TranscodingProfiles[0]).toMatchObject({ VideoCodec: "h264", AudioCodec: "aac" });
  });

  it("converts to H.264 and AAC first", () => {
    const profile = probe(/./);
    expect(profile.TranscodingProfiles[0]?.VideoCodec).toMatch(/^h264,hevc/);
    expect(profile.TranscodingProfiles[0]?.AudioCodec).toMatch(/^aac,/);
    expect(profile.DirectPlayProfiles.map(({ Container }) => Container)).toEqual(["mp4,m4v", "mkv", "webm"]);
  });

  it("allows HDR only when it is displayed correctly", () => {
    const range = (hdr: boolean) => probe(/./, { hdr }).CodecProfiles.find(({ Codec }) => Codec === "hevc")
      ?.Conditions.find(({ Property }) => Property === "VideoRangeType")?.Value;
    expect(range(false)).toBe("SDR");
    expect(range(true)).toContain("HDR10");
  });

  it("asks for codecs that fit into the container for mpv", () => {
    const target = (profile: ReturnType<typeof mpvDeviceProfile>) => profile.TranscodingProfiles[0];
    expect(target(mpvDeviceProfile())).toMatchObject({ Container: "mp4", VideoCodec: "hevc,h264,av1,vp9" });
    expect(target(mpvDeviceProfile("ts"))).toMatchObject({ Container: "ts", VideoCodec: "hevc,h264", AudioCodec: "aac,ac3,eac3" });
  });

  it("keeps bitrates within the 32 bit integers of Jellyfin", () => {
    for (const profile of [probe(/./), mpvDeviceProfile()]) expect(profile.MaxStreamingBitrate).toBeLessThan(2 ** 31);
  });
});
