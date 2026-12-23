use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};

use crate::config::MpvConfig;
use crate::error::{Error, Result};
use crate::ipc::Connection;
use crate::pipe::Pipe;
use crate::process::ChildProcess;
use crate::redact::redact;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq)]
pub enum MpvEvent {
    Property {
        name: String,
        value: Value,
    },
    StartFile,
    FileLoaded,
    PlaybackRestart,
    /// `error` is set when playback failed rather than ended.
    EndFile {
        reason: String,
        error: Option<String>,
    },
    /// Warnings and errors, already free of credentials.
    Log {
        level: String,
        text: String,
    },
    /// mpv has exited or crashed. Always the last event.
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
    Video,
    Audio,
    Subtitle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub kind: TrackKind,
    /// mpv's own number, used for selecting.
    pub id: i64,
    /// Stream index inside the file.
    pub stream_index: Option<i64>,
    pub external: bool,
    pub selected: bool,
}

/// Field names match `PlayerStats` in `packages/core/src/player.ts`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    /// Size of the film with square pixels, as the web player reports it.
    pub source_width: u32,
    pub source_height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub dropped_frames: u64,
    pub total_frames: u64,
    pub frame_time_ms: Option<f64>,
    pub av_sync_ms: Option<f64>,
    pub renderer: String,
}

/// One running mpv process.
pub struct Mpv {
    connection: Connection,
    process: Mutex<ChildProcess>,
    logs_to_file: bool,
}

impl Mpv {
    /// Starts mpv. `on_event` runs on the reader thread and must neither block
    /// nor call back into this object.
    pub fn spawn(
        config: &MpvConfig,
        mut on_event: impl FnMut(MpvEvent) + Send + 'static,
    ) -> Result<Self> {
        fs::create_dir_all(&config.cache_dir)?;
        let pipe_path = random_pipe_path()?;
        let mut process = ChildProcess::spawn(&config.executable, &config.arguments(&pipe_path))
            .map_err(Error::Spawn)?;
        let pipe = connect(&pipe_path, &mut process)?;
        let connection = Connection::open(pipe, move |message| match message {
            Some(message) => {
                if let Some(event) = typed_event(message) {
                    on_event(event);
                }
            }
            None => on_event(MpvEvent::Closed),
        })?;
        connection.command(json!(["request_log_messages", "warn"]))?;
        Ok(Self {
            connection,
            process: Mutex::new(process),
            logs_to_file: config.log_file.is_some(),
        })
    }

    pub fn process_id(&self) -> u32 {
        self.process
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .id()
    }

    pub fn command(&self, command: Value) -> Result<Value> {
        self.connection.command(command)
    }

    pub fn set(&self, property: &str, value: impl Into<Value>) -> Result<()> {
        self.command(json!(["set_property", property, value.into()]))
            .map(drop)
    }

    pub fn get(&self, property: &str) -> Result<Value> {
        self.command(json!(["get_property", property]))
    }

    /// The property arrives as [`MpvEvent::Property`], now and on every change.
    pub fn observe(&self, property: &str) -> Result<()> {
        self.command(json!(["observe_property", 1, property]))
            .map(drop)
    }

    /// Replaces the current file. Headers travel over the pipe only, so they
    /// never show up in the process list.
    pub fn load(
        &self,
        url: &str,
        headers: &BTreeMap<String, String>,
        start_seconds: f64,
    ) -> Result<()> {
        let fields = header_fields(headers)?;
        if self.logs_to_file && !fields.is_empty() {
            return Err(Error::HeadersWithLogFile);
        }
        self.set("http-header-fields", fields)?;
        let start = if start_seconds.is_finite() {
            start_seconds.max(0.0)
        } else {
            0.0
        };
        self.set("start", format!("{start:.3}"))?;
        // A film must not make mpv open other files, a HLS playlist consists of them.
        self.set("access-references", is_hls(url))?;
        self.command(json!(["loadfile", url, "replace"])).map(drop)
    }

    /// Unloads the file, empties the caches and forgets the headers.
    pub fn stop(&self) -> Result<()> {
        self.command(json!(["stop"]))?;
        self.set("http-header-fields", Vec::<String>::new())
    }

    pub fn set_paused(&self, paused: bool) -> Result<()> {
        self.set("pause", paused)
    }

    pub fn seek(&self, seconds: f64) -> Result<()> {
        if !seconds.is_finite() {
            return Err(Error::InvalidArgument("seek position"));
        }
        self.command(json!(["seek", seconds.max(0.0), "absolute"]))
            .map(drop)
    }

    /// `volume` from 0 to 1, perceived loudness.
    pub fn set_volume(&self, volume: f64) -> Result<()> {
        if !volume.is_finite() {
            return Err(Error::InvalidArgument("volume"));
        }
        self.set("volume", volume.clamp(0.0, 1.0) * 100.0)
    }

    pub fn set_muted(&self, muted: bool) -> Result<()> {
        self.set("mute", muted)
    }

    pub fn set_rate(&self, rate: f64) -> Result<()> {
        if !rate.is_finite() {
            return Err(Error::InvalidArgument("rate"));
        }
        self.set("speed", rate.clamp(0.25, 4.0))
    }

    /// `scale` 1 is the usual size. `raised` is the share of the surface to keep free at the bottom.
    pub fn set_subtitle_style(&self, scale: f64, raised: f64) -> Result<()> {
        if !scale.is_finite() || !raised.is_finite() {
            return Err(Error::InvalidArgument("subtitle style"));
        }
        self.set("sub-scale", scale.clamp(0.25, 4.0))?;
        self.set("sub-pos", 100.0 - raised.clamp(0.0, 0.5) * 100.0)
    }

    pub fn tracks(&self) -> Result<Vec<Track>> {
        let list = self.get("track-list")?;
        Ok(list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(track)
            .collect())
    }

    /// Selects a track by mpv's number, `None` switches the kind off.
    pub fn select_track(&self, kind: TrackKind, id: Option<i64>) -> Result<()> {
        let property = match kind {
            TrackKind::Video => "vid",
            TrackKind::Audio => "aid",
            TrackKind::Subtitle => "sid",
        };
        self.set(property, id.map_or_else(|| json!("no"), Value::from))
    }

    /// Loads an external subtitle file and selects it.
    pub fn add_subtitle(&self, url: &str) -> Result<()> {
        self.command(json!(["sub-add", url, "select"])).map(drop)
    }

    pub fn stats(&self) -> Result<Stats> {
        let number = |name: &str| self.get(name).ok().and_then(|v| v.as_f64());
        let count = |name: &str| number(name).map_or(0, |v| v.max(0.0) as u64);
        let video = self.get("video-dec-params").unwrap_or_default();
        let output = self.get("osd-dimensions").unwrap_or_default();
        let field = |from: &Value, key: &str| from.get(key).and_then(Value::as_u64).unwrap_or(0);
        let visible = |size: &str, before: &str, after: &str| {
            field(&output, size).saturating_sub(field(&output, before) + field(&output, after))
                as u32
        };
        Ok(Stats {
            source_width: field(&video, "dw") as u32,
            source_height: field(&video, "dh") as u32,
            output_width: visible("w", "ml", "mr"),
            output_height: visible("h", "mt", "mb"),
            dropped_frames: count("frame-drop-count") + count("decoder-frame-drop-count"),
            total_frames: count("estimated-frame-number"),
            frame_time_ms: self.get("vo-passes").ok().and_then(|v| pass_time_ms(&v)),
            av_sync_ms: number("avsync").map(|seconds| seconds * 1000.0),
            renderer: match self
                .get("hwdec-current")
                .ok()
                .as_ref()
                .and_then(Value::as_str)
            {
                Some(decoder) if decoder != "no" => format!("mpv gpu-next, {decoder}"),
                _ => "mpv gpu-next, software decoding".to_owned(),
            },
        })
    }

    /// Saves the picture as shown, all enhancement included.
    pub fn screenshot(&self, path: &Path) -> Result<()> {
        let path = path
            .to_str()
            .ok_or(Error::InvalidArgument("screenshot path"))?;
        self.command(json!(["screenshot-to-file", path, "window"]))
            .map(drop)
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        let _ = self.connection.command(json!(["quit"]));
        self.process
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .finish(Duration::from_secs(2));
    }
}

fn is_hls(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    path.to_ascii_lowercase().ends_with(".m3u8")
}

fn random_pipe_path() -> Result<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| Error::Io(e.into()))?;
    let name: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!(r"\\.\pipe\maggi-stream-{name}"))
}

fn connect(path: &str, process: &mut ChildProcess) -> Result<Pipe> {
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    loop {
        if let Ok(pipe) = Pipe::connect(path) {
            return Ok(pipe);
        }
        if process.has_exited() {
            return Err(Error::Closed);
        }
        if Instant::now() >= deadline {
            return Err(Error::ConnectTimeout);
        }
        thread::sleep(Duration::from_millis(15));
    }
}

/// A line break inside a header would let a value add further headers.
fn header_fields(headers: &BTreeMap<String, String>) -> Result<Vec<String>> {
    headers
        .iter()
        .map(|(name, value)| {
            let clean_name = !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            if !clean_name || value.chars().any(char::is_control) {
                return Err(Error::InvalidArgument("request header"));
            }
            Ok(format!("{name}: {value}"))
        })
        .collect()
}

fn text(message: &Value, key: &str) -> String {
    message
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn typed_event(mut message: Value) -> Option<MpvEvent> {
    Some(match message.get("event")?.as_str()? {
        "property-change" => MpvEvent::Property {
            name: text(&message, "name"),
            value: message
                .get_mut("data")
                .map(Value::take)
                .unwrap_or(Value::Null),
        },
        "start-file" => MpvEvent::StartFile,
        "file-loaded" => MpvEvent::FileLoaded,
        "playback-restart" => MpvEvent::PlaybackRestart,
        "end-file" => MpvEvent::EndFile {
            reason: text(&message, "reason"),
            error: message
                .get("file_error")
                .and_then(Value::as_str)
                .map(redact),
        },
        "log-message" => MpvEvent::Log {
            level: text(&message, "level"),
            text: redact(text(&message, "text").trim_end()),
        },
        _ => return None,
    })
}

fn track(value: &Value) -> Option<Track> {
    let flag = |key: &str| value.get(key).and_then(Value::as_bool).unwrap_or(false);
    Some(Track {
        kind: match value.get("type")?.as_str()? {
            "video" => TrackKind::Video,
            "audio" => TrackKind::Audio,
            "sub" => TrackKind::Subtitle,
            _ => return None,
        },
        id: value.get("id")?.as_i64()?,
        stream_index: value.get("ff-index").and_then(Value::as_i64),
        external: flag("external"),
        selected: flag("selected"),
    })
}

/// Sum of the average GPU time of all passes that draw a new frame.
fn pass_time_ms(passes: &Value) -> Option<f64> {
    let fresh = passes.get("fresh")?.as_array()?;
    let total: f64 = fresh.iter().filter_map(|p| p.get("avg")?.as_f64()).sum();
    (total > 0.0).then_some(total / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_cannot_be_split() {
        let header = |name: &str, value: &str| {
            header_fields(&BTreeMap::from([(name.to_owned(), value.to_owned())]))
        };
        assert_eq!(
            header("Authorization", "a, b=\"c\"").unwrap(),
            ["Authorization: a, b=\"c\""]
        );
        assert!(header("X", "a\r\nY: b").is_err());
        assert!(header("X: a\r\nY", "b").is_err());
        assert!(header("", "b").is_err());
    }

    #[test]
    fn pipe_names_differ() {
        assert_ne!(random_pipe_path().unwrap(), random_pipe_path().unwrap());
    }

    #[test]
    fn reads_events() {
        assert_eq!(
            typed_event(json!({"event":"end-file","reason":"error","file_error":"loading failed"})),
            Some(MpvEvent::EndFile {
                reason: "error".into(),
                error: Some("loading failed".into())
            })
        );
        assert_eq!(
            typed_event(json!({"event":"property-change","id":1,"name":"pause","data":true})),
            Some(MpvEvent::Property {
                name: "pause".into(),
                value: json!(true)
            })
        );
        assert_eq!(typed_event(json!({"event":"tick"})), None);
    }

    #[test]
    fn sums_pass_times() {
        let passes = json!({"fresh":[{"avg":1_000_000},{"avg":500_000}],"redraw":[{"avg":9}]});
        assert_eq!(pass_time_ms(&passes), Some(1.5));
        assert_eq!(pass_time_ms(&json!({"fresh":[]})), None);
    }
}
