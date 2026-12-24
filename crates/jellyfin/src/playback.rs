use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Value, json};

use crate::client::Client;
use crate::dto::{MediaSourceDto, MediaStreamDto, PlaybackInfoDto};
use crate::error::{Error, Result};
use crate::map::{media_version, seconds_to_ticks, ticks_to_seconds};
use crate::media::MediaVersion;

/// Jellyfin's index for "no subtitles".
const NO_SUBTITLES: i64 = -1;
/// Jellyfin falls back to 8 Mbit/s when a profile has no limit.
const UNLIMITED_BITRATE: u64 = 1_000_000_000;

/// Reasons that leave the video stream as it is and only touch container or audio.
const REMUX_REASONS: [&str; 12] = [
    "ContainerNotSupported",
    "AudioCodecNotSupported",
    "AudioIsExternal",
    "SecondaryAudioNotSupported",
    "AudioChannelsNotSupported",
    "AudioProfileNotSupported",
    "AudioSampleRateNotSupported",
    "AudioBitDepthNotSupported",
    "AudioBitrateNotSupported",
    "UnknownAudioStreamInfo",
    "StreamCountExceedsLimit",
    "DirectPlayError",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SubtitleSelection {
    /// The server's choice from the user's language settings.
    #[default]
    Automatic,
    Off,
    /// Jellyfin stream index.
    Track(i64),
}

#[derive(Debug, Clone, Default)]
pub struct PlaybackRequest {
    pub item_id: String,
    pub version_id: Option<String>,
    pub audio_index: Option<i64>,
    pub subtitle: SubtitleSelection,
    pub start_seconds: f64,
    /// Bits per second. `None` means original quality.
    pub max_bitrate: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayMethod {
    Direct,
    Remux,
    Transcode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    File,
    Hls,
}

/// Pass `url` and `headers` to mpv. The URL holds no credentials.
#[derive(Clone, PartialEq)]
pub struct PlaybackSource {
    pub item_id: String,
    pub version_id: String,
    pub play_session_id: String,
    pub method: PlayMethod,
    pub protocol: Protocol,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub start_seconds: f64,
    pub duration_seconds: Option<f64>,
    pub audio_index: Option<i64>,
    /// Without a `subtitle_url` the track is part of the file.
    pub subtitle_index: Option<i64>,
    /// Separate subtitle file, readable with the same headers.
    pub subtitle_url: Option<String>,
    pub version: MediaVersion,
}

impl std::fmt::Debug for PlaybackSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlaybackSource")
            .field("item_id", &self.item_id)
            .field("method", &self.method)
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

impl PlaybackSource {
    /// Place of the chosen audio track among the audio tracks inside the file,
    /// starting at 0. `None` leaves the choice to mpv, as for converted streams,
    /// which hold a single track.
    pub fn audio_position(&self) -> Option<usize> {
        let tracks = self
            .version
            .audio
            .iter()
            .filter(|t| !t.is_external)
            .map(|t| t.index);
        self.position(tracks, self.audio_index)
    }

    /// The same for subtitles.
    pub fn subtitle_position(&self) -> Option<usize> {
        let tracks = self
            .version
            .subtitles
            .iter()
            .filter(|t| !t.is_external)
            .map(|t| t.index);
        self.position(tracks, self.subtitle_index)
    }

    fn position(
        &self,
        mut tracks: impl Iterator<Item = i64>,
        wanted: Option<i64>,
    ) -> Option<usize> {
        if self.method != PlayMethod::Direct {
            return None;
        }
        tracks.position(|index| Some(index) == wanted)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PlaybackProgress<'a> {
    pub source: &'a PlaybackSource,
    pub position_seconds: f64,
    pub paused: bool,
    pub muted: bool,
    /// 0 to 1.
    pub volume: f64,
}

pub fn info_body(request: &PlaybackRequest) -> Value {
    let selects_track =
        request.audio_index.is_some() || request.subtitle != SubtitleSelection::Automatic;
    json!({
        "DeviceProfile": mpv_profile(),
        // The server ignores track indexes without a source id. The default
        // source shares the id of its item.
        "MediaSourceId": request.version_id.clone()
            .or_else(|| selects_track.then(|| request.item_id.replace('-', ""))),
        "AudioStreamIndex": request.audio_index,
        "SubtitleStreamIndex": match request.subtitle {
            SubtitleSelection::Automatic => None,
            SubtitleSelection::Off => Some(NO_SUBTITLES),
            SubtitleSelection::Track(index) => Some(index),
        },
        "MaxStreamingBitrate": request.max_bitrate,
        "StartTimeTicks": seconds_to_ticks(request.start_seconds),
    })
}

/// Container, video codecs and audio codecs of a conversion.
///
/// With FFmpeg 6.1, as in Ubuntu 24.04, mpv cannot start or seek inside a playlist of
/// MP4 files. TS works everywhere, but fewer codecs fit into it.
const CONVERSION: [&str; 3] = if cfg!(target_os = "linux") {
    ["ts", "hevc,h264", "aac,ac3,eac3"]
} else {
    ["mp4", "hevc,h264,av1,vp9", "aac,ac3,eac3,opus,flac"]
};

/// The same as `mpvDeviceProfile` in `packages/core`. mpv decodes practically
/// everything, so conversion only happens to stay below a bitrate limit.
fn mpv_profile() -> Value {
    let [container, video_codecs, audio_codecs] = CONVERSION;
    let text = ["srt", "subrip", "ass", "ssa", "vtt", "webvtt", "mov_text"];
    let graphics = ["pgssub", "dvdsub", "dvbsub"];
    let external = ["srt", "subrip", "ass", "ssa", "vtt"];
    let subtitles: Vec<Value> = text
        .iter()
        .chain(&graphics)
        .map(|format| json!({ "Format": format, "Method": "Embed" }))
        .chain(
            external
                .iter()
                .map(|format| json!({ "Format": format, "Method": "External" })),
        )
        .collect();
    json!({
        "Name": "maggi-stream mpv",
        "MaxStreamingBitrate": UNLIMITED_BITRATE,
        "MaxStaticBitrate": UNLIMITED_BITRATE,
        "DirectPlayProfiles": [{ "Type": "Video", "Container": "" }],
        "TranscodingProfiles": [{
            "Type": "Video",
            "Context": "Streaming",
            "Protocol": "hls",
            "Container": container,
            "VideoCodec": video_codecs,
            "AudioCodec": audio_codecs,
            "MaxAudioChannels": "8",
            "MinSegments": 1,
        }],
        "CodecProfiles": [],
        "SubtitleProfiles": subtitles,
    })
}

pub fn source(
    client: &Client,
    request: &PlaybackRequest,
    info: PlaybackInfoDto,
) -> Result<PlaybackSource> {
    if info.error_code.as_deref() == Some("NotAllowed") {
        return Err(Error::Forbidden);
    }
    let mut sources = info.media_sources;
    let wanted = sources
        .iter()
        .position(|s| Some(&s.id) == request.version_id.as_ref());
    if sources.is_empty() {
        return Err(Error::NotFound);
    }
    let mut source = sources.swap_remove(wanted.unwrap_or(0));
    let transcoding_url = source.transcoding_url.take().filter(|url| !url.is_empty());

    let subtitle_index = match request.subtitle {
        SubtitleSelection::Automatic => source.default_subtitle_stream_index,
        SubtitleSelection::Off => None,
        SubtitleSelection::Track(index) => Some(index),
    };
    let subtitle = source
        .media_streams
        .iter()
        .find(|s| s.r#type == "Subtitle" && Some(s.index) == subtitle_index);

    let (method, protocol, url) = if source.supports_direct_play {
        let mut query = vec![
            ("Static".into(), "true".into()),
            ("MediaSourceId".into(), source.id.clone()),
        ];
        query.extend(source.etag.clone().map(|tag| ("Tag".into(), tag)));
        let path = format!("/Videos/{}/stream", crate::http::encode(&request.item_id));
        (
            PlayMethod::Direct,
            Protocol::File,
            client.url(&path, &query),
        )
    } else if let Some(url) = transcoding_url {
        let url = without_credentials(&url);
        (
            conversion_method(&url),
            Protocol::Hls,
            format!("{}{url}", client.server()),
        )
    } else {
        return Err(Error::Forbidden);
    };

    Ok(PlaybackSource {
        subtitle_index: subtitle.map(|s| s.index),
        subtitle_url: subtitle.and_then(|s| subtitle_url(client, &request.item_id, &source, s)),
        item_id: request.item_id.clone(),
        version_id: source.id.clone(),
        play_session_id: info.play_session_id,
        method,
        protocol,
        url,
        headers: BTreeMap::from([("Authorization".to_owned(), client.authorization())]),
        start_seconds: request.start_seconds,
        duration_seconds: source.run_time_ticks.map(ticks_to_seconds),
        audio_index: request.audio_index.or(source.default_audio_stream_index),
        version: media_version(source),
    })
}

fn subtitle_url(
    client: &Client,
    item_id: &str,
    source: &MediaSourceDto,
    stream: &MediaStreamDto,
) -> Option<String> {
    if stream.delivery_method.as_deref() != Some("External") {
        return None;
    }
    let path = match &stream.delivery_url {
        Some(url) if url.starts_with('/') && !stream.is_external_url => without_credentials(url),
        _ => format!(
            "/Videos/{}/{}/Subtitles/{}/0/Stream.vtt",
            crate::http::encode(item_id),
            crate::http::encode(&source.id),
            stream.index
        ),
    };
    Some(format!("{}{path}", client.server()))
}

/// Jellyfin puts the access token into the URLs it builds. It belongs into the
/// header, where it does not end up in logs.
fn without_credentials(url: &str) -> String {
    let Some((path, query)) = url.split_once('?') else {
        return url.to_owned();
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let name = pair
                .split('=')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            !matches!(name.as_str(), "apikey" | "api_key")
        })
        .collect();
    format!("{path}?{}", kept.join("&"))
}

fn conversion_method(url: &str) -> PlayMethod {
    let reasons = url
        .split(['?', '&'])
        .find_map(|pair| pair.strip_prefix("TranscodeReasons="))
        .unwrap_or_default()
        .replace("%2C", ",")
        .replace("%2c", ",");
    let only_container = reasons
        .split(',')
        .filter(|r| !r.is_empty())
        .all(|r| REMUX_REASONS.contains(&r));
    if only_container {
        PlayMethod::Remux
    } else {
        PlayMethod::Transcode
    }
}

pub fn progress_body(progress: &PlaybackProgress<'_>) -> Value {
    let source = progress.source;
    json!({
        "ItemId": source.item_id,
        "MediaSourceId": source.version_id,
        "PlaySessionId": source.play_session_id,
        "PlayMethod": match source.method {
            PlayMethod::Direct => "DirectPlay",
            PlayMethod::Remux => "DirectStream",
            PlayMethod::Transcode => "Transcode",
        },
        "PositionTicks": seconds_to_ticks(progress.position_seconds),
        "AudioStreamIndex": source.audio_index,
        "SubtitleStreamIndex": source.subtitle_index.unwrap_or(NO_SUBTITLES),
        "CanSeek": true,
        "IsPaused": progress.paused,
        "IsMuted": progress.muted,
        "VolumeLevel": (progress.volume.clamp(0.0, 1.0) * 100.0).round() as u32,
    })
}

pub fn stopped_body(progress: &PlaybackProgress<'_>) -> Value {
    json!({
        "ItemId": progress.source.item_id,
        "MediaSourceId": progress.source.version_id,
        "PlaySessionId": progress.source.play_session_id,
        "PositionTicks": seconds_to_ticks(progress.position_seconds),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_tokens_from_server_urls() {
        assert_eq!(
            without_credentials("/Videos/1/master.m3u8?a=1&ApiKey=secret&b=2&api_key=x"),
            "/Videos/1/master.m3u8?a=1&b=2"
        );
        assert_eq!(without_credentials("/plain"), "/plain");
    }

    #[test]
    fn tells_remux_from_transcode() {
        assert_eq!(
            conversion_method(
                "/m?x=1&TranscodeReasons=ContainerNotSupported%2CAudioCodecNotSupported"
            ),
            PlayMethod::Remux
        );
        assert_eq!(
            conversion_method("/m?TranscodeReasons=ContainerBitrateExceedsLimit"),
            PlayMethod::Transcode
        );
    }

    #[test]
    fn track_selection_needs_a_source_id() {
        let request = PlaybackRequest {
            item_id: "a-b".into(),
            subtitle: SubtitleSelection::Off,
            ..Default::default()
        };
        let body = info_body(&request);
        assert_eq!(body["MediaSourceId"], "ab");
        assert_eq!(body["SubtitleStreamIndex"], -1);
        let automatic = info_body(&PlaybackRequest {
            item_id: "a-b".into(),
            ..Default::default()
        });
        assert_eq!(automatic["MediaSourceId"], Value::Null);
    }
}
