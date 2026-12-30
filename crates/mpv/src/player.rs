use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};

use crate::client::{Mpv, MpvEvent, Stats, TrackKind};
use crate::config::MpvConfig;
use crate::enhance::{EnhancePlan, EnhanceSettings, PictureSize, RenderContext, SourceInfo, plan};
use crate::error::Result;
use crate::platform::{self, KeepAwake};

/// Position updates are sent at most this often, everything else at once.
const POSITION_INTERVAL: Duration = Duration::from_millis(250);
/// Window resizing settles for this long before the filter chain is rebuilt.
const RESIZE_SETTLE: Duration = Duration::from_millis(200);
/// How long after a jump mpv may report a false end of the film.
const FALSE_END: Duration = Duration::from_secs(5);
/// Time for mpv to react to a repeated jump.
const JUMP_SETTLE: Duration = Duration::from_millis(150);
const MAX_REPEATS: u8 = 3;
/// The first place to jump to. The sound of a converted film often starts a little before
/// the picture. FFmpeg refuses to jump to a time before the first picture, and mpv then
/// stays at the end of the film.
const FIRST_TARGET: f64 = 0.1;
/// Each repeat of a jump goes this much further, for films with a larger gap.
const REPEAT_STEP: f64 = 0.2;

const OBSERVED: [&str; 12] = [
    "pause",
    "time-pos",
    "duration",
    "demuxer-cache-time",
    "demuxer-cache-idle",
    "volume",
    "mute",
    "speed",
    "paused-for-cache",
    "seeking",
    "eof-reached",
    "video-dec-params",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Idle,
    Loading,
    Playing,
    Paused,
    Buffering,
    Ended,
    Error,
}

/// Same shape as `PlayerState` in `packages/core/src/player.ts`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub status: Status,
    pub error: Option<String>,
    pub position_seconds: f64,
    pub duration_seconds: f64,
    pub buffered_seconds: f64,
    /// mpv reads no further because the cache is full or holds the rest of the film.
    #[serde(skip)]
    pub buffer_full: bool,
    pub volume: f64,
    pub muted: bool,
    pub rate: f64,
    /// `None` until the first frame is known.
    pub picture: Option<PictureSize>,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            status: Status::Idle,
            error: None,
            position_seconds: 0.0,
            duration_seconds: 0.0,
            buffered_seconds: 0.0,
            buffer_full: false,
            volume: 1.0,
            muted: false,
            rate: 1.0,
            picture: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    State(PlayerState),
    /// Warning or error from mpv, free of credentials.
    Log(String),
    /// mpv is gone. Create a new [`Player`] to continue.
    Closed,
}

/// Which subtitles to show once a file has been opened.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SubtitleChoice {
    /// What the file marks as default.
    #[default]
    Automatic,
    Off,
    /// Place among the subtitle tracks inside the file, starting at 0.
    Embedded(usize),
    /// Separate file, loaded with the same headers.
    External(String),
}

#[derive(Debug, Clone, Default)]
pub struct LoadRequest {
    pub url: String,
    /// Sent with every request of this file. Kept out of the process list.
    pub headers: BTreeMap<String, String>,
    pub start_seconds: f64,
    /// Place among the audio tracks inside the file, starting at 0. `None` for
    /// the default track.
    pub audio: Option<usize>,
    pub subtitles: SubtitleChoice,
}

enum Message {
    Mpv(MpvEvent),
    Enhance(EnhanceSettings),
    Compare(Option<f64>),
    Surface { size: (u32, u32), hdr: bool },
}

/// The last jump, to tell a real end of the film from a false one.
struct Seek {
    target: f64,
    at: Instant,
    repeats: u8,
}

impl Seek {
    /// Whether an end reported at `now` is a real one. A false one follows the jump at once.
    fn may_have_ended(&self, state: &PlayerState, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.at);
        let reached = self.target + elapsed.as_secs_f64() * state.rate;
        elapsed > FALSE_END || reached > state.duration_seconds - 1.0
    }
}

#[derive(Default)]
struct Shared {
    state: PlayerState,
    seek: Option<Seek>,
    /// What the user wants. mpv also pauses on its own at the end of a film.
    paused: bool,
    tracks: Option<(Option<usize>, SubtitleChoice)>,
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Playback with state tracking and live picture enhancement.
///
/// Methods block until mpv has answered, usually well below a millisecond.
pub struct Player {
    mpv: Arc<Mpv>,
    shared: Arc<Mutex<Shared>>,
    messages: Sender<Message>,
}

impl Player {
    /// Starts mpv without loading anything. `rtx_available` comes from
    /// [`crate::display::nvidia_adapter`]. `on_event` runs on a worker thread
    /// and may call back into the player.
    pub fn start(
        config: &MpvConfig,
        rtx_available: bool,
        on_event: impl Fn(PlayerEvent) + Send + 'static,
    ) -> Result<Self> {
        let (messages, inbox) = mpsc::channel();
        let events = messages.clone();
        let mpv = Arc::new(Mpv::spawn(config, move |event| {
            // Fails only after the worker has ended.
            let _ = events.send(Message::Mpv(event));
        })?);
        for property in OBSERVED {
            mpv.observe(property)?;
        }
        let shared = Arc::new(Mutex::new(Shared::default()));
        let worker = Worker {
            mpv: Arc::downgrade(&mpv),
            shared: Arc::clone(&shared),
            shader_dir: config.cache_dir.join("shaders"),
            on_event: Box::new(on_event),
            flags: Flags {
                paused: false,
                ..Flags::default()
            },
            settings: EnhanceSettings::default(),
            context: RenderContext {
                source: None,
                surface: (0, 0),
                compare: None,
                rtx_available,
                hdr_display: false,
            },
            applied: EnhancePlan::default(),
            sent: PlayerState::default(),
            sent_at: Instant::now(),
            enhance_due: None,
            check_due: None,
            awake: KeepAwake::new(),
        };
        thread::Builder::new()
            .name("mpv-player".into())
            .stack_size(512 * 1024)
            .spawn(move || worker.run(&inbox))?;
        Ok(Self {
            mpv,
            shared,
            messages,
        })
    }

    /// Direct access for everything this type does not cover.
    pub fn mpv(&self) -> &Mpv {
        &self.mpv
    }

    pub fn state(&self) -> PlayerState {
        lock(&self.shared).state.clone()
    }

    pub fn load(&self, request: LoadRequest) -> Result<()> {
        {
            let mut shared = lock(&self.shared);
            shared.tracks = Some((request.audio, request.subtitles));
            shared.state.status = Status::Loading;
            shared.state.error = None;
            shared.state.position_seconds = request.start_seconds;
            shared.state.duration_seconds = 0.0;
            shared.seek = None;
            shared.paused = false;
        }
        self.mpv
            .load(&request.url, &request.headers, request.start_seconds)?;
        // Not before: at the end of the film before, mpv would pause again at once, and the
        // new one would wait for somebody to press play.
        self.mpv.set_paused(false)
    }

    /// Unloads the file and frees its buffers. mpv keeps running.
    pub fn stop(&self) -> Result<()> {
        self.mpv.stop()
    }

    pub fn play(&self) -> Result<()> {
        lock(&self.shared).paused = false;
        self.mpv.set_paused(false)
    }

    pub fn pause(&self) -> Result<()> {
        lock(&self.shared).paused = true;
        self.mpv.set_paused(true)
    }

    pub fn seek(&self, seconds: f64) -> Result<()> {
        let seconds = seconds.max(FIRST_TARGET);
        lock(&self.shared).seek = Some(Seek {
            target: seconds,
            at: Instant::now(),
            repeats: 0,
        });
        self.mpv.seek(seconds)
    }

    pub fn set_volume(&self, volume: f64) -> Result<()> {
        self.mpv.set_volume(volume)
    }

    pub fn set_muted(&self, muted: bool) -> Result<()> {
        self.mpv.set_muted(muted)
    }

    pub fn set_rate(&self, rate: f64) -> Result<()> {
        self.mpv.set_rate(rate)
    }

    pub fn set_subtitle_style(&self, scale: f64, raised: f64) -> Result<()> {
        self.mpv.set_subtitle_style(scale, raised)
    }

    pub fn stats(&self) -> Result<Stats> {
        self.mpv.stats()
    }

    /// Applies live. Rapid changes are merged, only the latest one counts.
    pub fn set_enhance(&self, settings: EnhanceSettings) {
        let _ = self.messages.send(Message::Enhance(settings));
    }

    /// Split position across the visible part of the picture, original on the left. Needs the
    /// custom engine. RTX filters run earlier and therefore affect both sides.
    pub fn set_compare(&self, split: Option<f64>) {
        let _ = self
            .messages
            .send(Message::Compare(split.filter(|s| s.is_finite())));
    }

    /// Size of the video surface in physical pixels and whether its monitor
    /// currently runs in HDR.
    pub fn set_surface(&self, size: (u32, u32), hdr: bool) {
        let _ = self.messages.send(Message::Surface { size, hdr });
    }
}

/// Raw playback flags from which the status is derived.
#[derive(Default)]
struct Flags {
    loaded: bool,
    paused: bool,
    waiting: bool,
    seeking: bool,
    ended: bool,
}

struct Worker {
    mpv: std::sync::Weak<Mpv>,
    shared: Arc<Mutex<Shared>>,
    shader_dir: PathBuf,
    on_event: Box<dyn Fn(PlayerEvent) + Send>,
    flags: Flags,
    settings: EnhanceSettings,
    context: RenderContext,
    applied: EnhancePlan,
    sent: PlayerState,
    sent_at: Instant,
    enhance_due: Option<Instant>,
    /// When to look whether a repeated jump has worked.
    check_due: Option<Instant>,
    awake: KeepAwake,
}

impl Worker {
    fn run(mut self, inbox: &Receiver<Message>) {
        loop {
            let due = self.enhance_due.into_iter().chain(self.check_due).min();
            let message = match due {
                None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(due) => inbox.recv_timeout(due.saturating_duration_since(Instant::now())),
            };
            match message {
                Ok(Message::Mpv(MpvEvent::Closed)) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(message) => self.handle(message),
                Err(RecvTimeoutError::Timeout) => {
                    let now = Instant::now();
                    if self.check_due.take_if(|due| *due <= now).is_some() {
                        self.check_jump();
                    }
                    if self.enhance_due.take_if(|due| *due <= now).is_some() {
                        self.apply_enhance();
                    }
                }
            }
        }
        (self.on_event)(PlayerEvent::Closed);
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::Mpv(event) => self.handle_event(event),
            Message::Enhance(settings) => {
                self.settings = settings;
                self.schedule_enhance(Duration::ZERO);
            }
            Message::Compare(split) => {
                self.context.compare = split;
                self.schedule_enhance(Duration::ZERO);
            }
            Message::Surface { size, hdr } => {
                if (self.context.surface, self.context.hdr_display) != (size, hdr) {
                    self.context.surface = size;
                    self.context.hdr_display = hdr;
                    // Restarts the wait on purpose, a drag sends many sizes.
                    self.enhance_due = Some(Instant::now() + RESIZE_SETTLE);
                }
            }
        }
    }

    fn schedule_enhance(&mut self, delay: Duration) {
        let due = Instant::now() + delay;
        self.enhance_due = Some(self.enhance_due.map_or(due, |current| current.min(due)));
    }

    fn handle_event(&mut self, event: MpvEvent) {
        match event {
            MpvEvent::Property { name, value } => self.handle_property(&name, &value),
            MpvEvent::StartFile => {
                self.check_due = None;
                self.flags = Flags {
                    paused: self.flags.paused,
                    ..Flags::default()
                };
                self.update(|state| state.error = None);
            }
            MpvEvent::FileLoaded => {
                self.flags.loaded = true;
                self.select_tracks();
                self.update(|_| {});
            }
            MpvEvent::EndFile { reason, error } => {
                // `stop` and `redirect` mean that something else follows.
                self.flags.loaded = false;
                self.flags.ended = reason == "eof";
                if reason == "error" {
                    let text = error.unwrap_or_else(|| "The file could not be played.".into());
                    self.update(|state| state.error = Some(text));
                } else if reason != "redirect" {
                    self.update(|_| {});
                }
            }
            MpvEvent::Log { level, text } => {
                (self.on_event)(PlayerEvent::Log(format!("{level}: {text}")));
            }
            // mpv leaves out changes of `eof-reached` that follow each other quickly.
            MpvEvent::PlaybackRestart if self.flags.ended && self.check_due.is_none() => {
                self.check_jump();
            }
            MpvEvent::PlaybackRestart | MpvEvent::Closed => {}
        }
    }

    fn handle_property(&mut self, name: &str, value: &Value) {
        let flag = value.as_bool().unwrap_or(false);
        let number = value.as_f64();
        match name {
            "pause" if flag && self.repeats_jump() => {}
            "pause" => {
                self.flags.paused = flag;
                lock(&self.shared).paused = flag;
            }
            "eof-reached" if flag && self.repeats_jump() => {}
            "eof-reached" => self.flags.ended = flag,
            "video-dec-params" => {
                self.context.source = source_info(value);
                if self.context.source.is_some() {
                    self.schedule_enhance(Duration::ZERO);
                } else {
                    self.update(|state| state.picture = None);
                }
                return;
            }
            _ => {}
        }
        self.update(|state| match (name, number) {
            ("time-pos", Some(seconds)) => state.position_seconds = seconds.max(0.0),
            ("duration", Some(seconds)) => state.duration_seconds = seconds,
            ("demuxer-cache-time", Some(seconds)) => state.buffered_seconds = seconds,
            ("demuxer-cache-idle", _) => state.buffer_full = flag,
            ("volume", Some(percent)) => state.volume = (percent / 100.0).clamp(0.0, 1.0),
            ("speed", Some(rate)) => state.rate = rate,
            ("mute", _) => state.muted = flag,
            _ => {}
        });
    }

    /// Once a converted film has been read to its end, the next jump out of the cache makes
    /// mpv report the end of the film at once and pause (seen with FFmpeg 6.1 and 8.0). The
    /// same jump works the second time. Returns whether the end was such a false one.
    fn repeats_jump(&mut self) -> bool {
        if self.check_due.is_some() {
            return true;
        }
        let Some(mpv) = self.mpv.upgrade() else {
            return false;
        };
        let (target, paused) = {
            let mut shared = lock(&self.shared);
            let Shared {
                state,
                seek: Some(seek),
                paused,
                ..
            } = &mut *shared
            else {
                return false;
            };
            let by_user = *paused && !self.flags.paused;
            if by_user || seek.repeats == MAX_REPEATS || seek.may_have_ended(state, Instant::now())
            {
                return false;
            }
            if seek.repeats > 0 {
                seek.target += REPEAT_STEP;
            }
            seek.repeats += 1;
            seek.at = Instant::now();
            (seek.target, *paused)
        };
        self.report(mpv.seek(target).and_then(|()| mpv.set_paused(paused)));
        self.check_due = Some(Instant::now() + JUMP_SETTLE);
        true
    }

    /// Events of a jump may be missing or late, so this asks mpv for its state.
    fn check_jump(&mut self) {
        let Some(mpv) = self.mpv.upgrade() else {
            return;
        };
        let is = |name| mpv.get(name).is_ok_and(|value| value == Value::Bool(true));
        let (paused, ended) = (is("pause"), is("eof-reached"));
        let wanted = lock(&self.shared).paused;
        if (ended || paused && !wanted) && self.repeats_jump() {
            return;
        }
        self.flags.paused = paused;
        self.flags.ended = ended;
        lock(&self.shared).paused = paused;
        self.update(|_| {});
    }

    fn update(&mut self, change: impl FnOnce(&mut PlayerState)) {
        let state = {
            let mut shared = lock(&self.shared);
            change(&mut shared.state);
            shared.state.status = self.flags.status(&shared.state);
            shared.state.clone()
        };
        let only_time_moved = PlayerState {
            position_seconds: self.sent.position_seconds,
            buffered_seconds: self.sent.buffered_seconds,
            buffer_full: self.sent.buffer_full,
            ..state.clone()
        } == self.sent;
        if state == self.sent || (only_time_moved && self.sent_at.elapsed() < POSITION_INTERVAL) {
            return;
        }
        if state.status != self.sent.status {
            let running = matches!(state.status, Status::Playing | Status::Buffering);
            self.awake.set(running);
        }
        self.sent = state.clone();
        self.sent_at = Instant::now();
        (self.on_event)(PlayerEvent::State(state));
    }

    fn select_tracks(&self) {
        let (Some(mpv), Some((audio, subtitles))) =
            (self.mpv.upgrade(), lock(&self.shared).tracks.take())
        else {
            return;
        };
        let tracks = mpv.tracks().unwrap_or_default();
        let find = |kind: TrackKind, position: usize| {
            tracks
                .iter()
                .filter(|t| t.kind == kind && !t.external)
                .nth(position)
                .map(|t| t.id)
        };
        let result = audio
            .and_then(|position| find(TrackKind::Audio, position))
            .map_or(Ok(()), |id| mpv.select_track(TrackKind::Audio, Some(id)))
            .and_then(|()| match subtitles {
                SubtitleChoice::Automatic => Ok(()),
                SubtitleChoice::Off => mpv.select_track(TrackKind::Subtitle, None),
                SubtitleChoice::Embedded(position) => {
                    mpv.select_track(TrackKind::Subtitle, find(TrackKind::Subtitle, position))
                }
                SubtitleChoice::External(url) => mpv.add_subtitle(&url),
            });
        self.report(result);
    }

    fn apply_enhance(&mut self) {
        let Some(mpv) = self.mpv.upgrade() else {
            return;
        };
        let next = plan(&self.settings, &self.context);
        let result = self.apply(&mpv, &next);
        if result.is_ok() {
            self.update(|state| state.picture = next.picture);
        }
        // Remembered even after a failure, otherwise every resize would repeat it.
        self.applied = next;
        self.report(result);
    }

    fn apply(&self, mpv: &Mpv, next: &EnhancePlan) -> Result<()> {
        for option in &next.options {
            let unused = platform::UNUSED_OPTIONS.contains(&option.0);
            if !unused && !self.applied.options.contains(option) {
                mpv.set(option.0, option.1.as_str())?;
            }
        }
        if next.filters != self.applied.filters {
            mpv.set("vf", next.filters.as_str())?;
        }
        // Values first, so that a new shader starts with the right ones.
        if next.parameters != self.applied.parameters && next.shader.is_some() {
            mpv.set("glsl-shader-opts", next.parameter_list())?;
        }
        if next.shader != self.applied.shader {
            let files = match &next.shader {
                None => json!([]),
                Some(shader) => {
                    fs::create_dir_all(&self.shader_dir)?;
                    let path = self.shader_dir.join(&shader.name);
                    fs::write(&path, &shader.source)?;
                    json!([path])
                }
            };
            mpv.set("glsl-shaders", files)?;
        }
        Ok(())
    }

    fn report(&self, result: Result<()>) {
        if let Err(error) = result {
            (self.on_event)(PlayerEvent::Log(format!("error: {error}")));
        }
    }
}

impl Flags {
    fn status(&self, state: &PlayerState) -> Status {
        if state.error.is_some() {
            Status::Error
        } else if self.ended {
            Status::Ended
        } else if !self.loaded {
            match state.status {
                Status::Loading => Status::Loading,
                _ => Status::Idle,
            }
        } else if self.paused {
            Status::Paused
        } else if self.waiting || self.seeking {
            Status::Buffering
        } else {
            Status::Playing
        }
    }
}

fn source_info(parameters: &Value) -> Option<SourceInfo> {
    let size = |key: &str| {
        let value = parameters.get(key)?.as_u64()?;
        u32::try_from(value).ok().filter(|v| *v > 0)
    };
    let transfer = parameters
        .get("gamma")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (width, height) = (size("w")?, size("h")?);
    Some(SourceInfo {
        width,
        height,
        display: size("dw").zip(size("dh")).unwrap_or((width, height)),
        hdr: matches!(transfer, "pq" | "hlg"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_end_right_after_a_jump_is_a_false_one() {
        let film = PlayerState {
            duration_seconds: 60.0,
            ..Default::default()
        };
        let ended = |target, seconds: f64, state: &PlayerState| {
            let at = Instant::now();
            let seek = Seek {
                target,
                at,
                repeats: 0,
            };
            seek.may_have_ended(state, at + Duration::from_secs_f64(seconds))
        };
        assert!(!ended(0.0, 0.0, &film));
        assert!(!ended(50.0, 4.0, &film));
        // Into the last second, and played to the end.
        assert!(ended(59.5, 0.0, &film));
        assert!(ended(56.0, 4.0, &film));
        assert!(ended(0.0, 60.0, &film));
        // Also when the speed or the length does not say it.
        assert!(ended(20.0, 20.0, &film));
        assert!(ended(0.0, 0.0, &PlayerState::default()));
        let fast = PlayerState { rate: 2.0, ..film };
        assert!(ended(52.0, 4.0, &fast));
    }

    #[test]
    fn status_priorities() {
        let state = PlayerState::default();
        let status = |flags: Flags| flags.status(&state);
        assert_eq!(status(Flags::default()), Status::Idle);
        assert_eq!(
            status(Flags {
                loaded: true,
                ..Default::default()
            }),
            Status::Playing
        );
        assert_eq!(
            status(Flags {
                loaded: true,
                waiting: true,
                ..Default::default()
            }),
            Status::Buffering
        );
        assert_eq!(
            status(Flags {
                loaded: true,
                waiting: true,
                paused: true,
                ..Default::default()
            }),
            Status::Paused
        );
        assert_eq!(
            status(Flags {
                loaded: true,
                ended: true,
                ..Default::default()
            }),
            Status::Ended
        );
        let loading = PlayerState {
            status: Status::Loading,
            ..Default::default()
        };
        assert_eq!(Flags::default().status(&loading), Status::Loading);
        let failed = PlayerState {
            error: Some("x".into()),
            ..Default::default()
        };
        assert_eq!(
            Flags {
                loaded: true,
                ..Default::default()
            }
            .status(&failed),
            Status::Error
        );
    }

    #[test]
    fn detects_hdr_sources() {
        assert_eq!(
            source_info(&json!({"w": 3840, "h": 1608, "gamma": "pq"})),
            Some(SourceInfo {
                width: 3840,
                height: 1608,
                display: (3840, 1608),
                hdr: true
            })
        );
        let dvd = source_info(&json!({"w": 720, "h": 576, "dw": 1024, "dh": 576})).unwrap();
        assert_eq!((dvd.width, dvd.display), (720, (1024, 576)));
        assert_eq!(source_info(&Value::Null), None);
    }
}
