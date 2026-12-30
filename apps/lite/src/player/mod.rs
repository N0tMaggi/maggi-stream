//! Playing a title: mpv, the server and the controls. mpv only runs while the
//! player is open.

mod report;
pub mod shortcuts;
pub mod tracks;
pub mod view;

#[cfg(windows)]
use std::path::PathBuf;
use std::sync::Arc;

use maggi_jellyfin::{
    Client, Error, ItemKind, MediaItem, MediaItemDetails, PlayMethod, PlaybackProgress,
    PlaybackRequest, PlaybackSource, SubtitleSelection,
};
use maggi_media_keys::{MediaKey, MediaKeys, NowPlaying, Playback};
use maggi_mpv::enhance::Engine;
#[cfg(target_os = "linux")]
use maggi_mpv::find_mpv;
use maggi_mpv::{
    LoadRequest, MemoryProfile, MpvConfig, Player, PlayerEvent, PlayerState, Stats, Status,
    SubtitleChoice, TrackKind, display,
};
use maggi_pop_out::{Event as PopOutEvent, PopOut, Screen};

use self::report::{Report, Watch};
use self::shortcuts::Shortcut;
use crate::app::browse::Page;
use crate::app::{Action, App, PaneId, PlayerAction};
use crate::format;
use crate::gfx::Rect;
use crate::jobs::Worker;
use crate::menu::SPEEDS;
use crate::picture::{self, Capabilities};
use crate::settings::Settings;
use crate::text::server_error;
use crate::ui::{Cursor, KeyCode, Surface, Timer, set_cursor};

const IDLE: u32 = 3000;
const REPORT_INTERVAL: u32 = 10_000;
const COUNTDOWN: u32 = 8;
/// Most credits are at least this long, in seconds. `apps/web` has the same value.
const BEFORE_END: f64 = 45.0;
/// From here on, in seconds, the key for the previous title starts this one again.
const RESTART_AFTER: f64 = 10.0;
/// Below the bitrate of the file, so that Jellyfin converts it.
const FALLBACK_BITRATE: u64 = 8_000_000;

pub enum Phase {
    Loading,
    Ready,
    Failed(String),
}

pub struct PlayerScreen {
    /// Answers for an older player are recognised by this number.
    id: u64,
    /// Has the surface inside while it exists.
    pop_out: Option<PopOut>,
    screen: Screen,
    surface: Option<Surface>,
    engine: Option<Worker<Player>>,
    reporter: Worker<Client>,
    media_keys: Option<MediaKeys>,
    /// Counts the loads, so that an outdated answer is dropped.
    attempt: u64,
    pub details: Option<MediaItemDetails>,
    pub next: Option<MediaItem>,
    previous: Option<MediaItem>,
    pub request: PlaybackRequest,
    pub source: Option<Arc<PlaybackSource>>,
    pub phase: Phase,
    /// The original failed and the server converts instead.
    converting: bool,
    pub state: PlayerState,
    watch: Watch,

    pub controls_shown: bool,
    pub panel_shown: bool,
    pub stats_shown: bool,
    pub help_shown: bool,
    pub stats: Option<Stats>,
    pub comparing: bool,
    pub split: f64,
    /// Position under the pointer while the seek bar is dragged.
    pub scrub: Option<f64>,
    pub countdown: Option<u32>,
    offer_hidden: bool,
}

impl PlayerScreen {
    pub fn position(&self) -> f64 {
        self.scrub.unwrap_or(self.watch.position)
    }

    pub fn is_active(&self) -> bool {
        matches!(self.state.status, Status::Playing | Status::Buffering)
    }

    pub fn has_ended(&self) -> bool {
        matches!(self.phase, Phase::Ready) && self.state.status == Status::Ended
    }

    /// Whether the credits are running and another episode follows.
    fn offers_next(&self) -> bool {
        let playing = matches!(
            self.state.status,
            Status::Playing | Status::Paused | Status::Buffering
        );
        matches!(self.phase, Phase::Ready)
            && playing
            && self.next.is_some()
            && !self.offer_hidden
            && is_near_end(self.watch.position, self.state.duration_seconds)
    }

    /// Whether hiding the controls would get in the way.
    fn keeps_controls(&self) -> bool {
        !matches!(self.phase, Phase::Ready)
            || self.state.status != Status::Playing
            || self.panel_shown
            || self.help_shown
            || self.scrub.is_some()
    }

    fn engine(&self, task: impl FnOnce(&Player) -> maggi_mpv::Result<()> + Send + 'static) {
        if let Some(engine) = &self.engine {
            // Fails when mpv is gone, which arrives as an event of its own.
            engine.run(move |player| drop(task(player)));
        }
    }

    fn report(&self, report: Option<Report>) {
        let (Some(report), Some(source)) = (report, self.source.clone()) else {
            return;
        };
        let (position, paused) = (self.watch.position, self.watch.paused);
        let (muted, volume) = (self.state.muted, self.state.volume);
        self.reporter.run(move |client| {
            let progress = PlaybackProgress {
                source: &source,
                position_seconds: position,
                paused,
                muted,
                volume,
            };
            // A lost report is replaced by the next one.
            let _ = match report {
                Report::Start => client.report_start(&progress),
                Report::Progress => client.report_progress(&progress),
                Report::Stopped => client.report_stopped(&progress),
            };
        });
    }
}

impl App {
    pub fn capabilities(&self) -> Capabilities {
        Capabilities {
            rtx: self.adapter.as_ref().is_some_and(|adapter| adapter.rtx),
            hdr: self.hdr,
        }
    }

    /// The player while it fills the main window. Not while the film has its own.
    pub fn film_here(&self) -> Option<&PlayerScreen> {
        self.player.as_ref().filter(|p| p.pop_out.is_none())
    }

    // --- Opening and closing ---

    /// `start` in seconds, `None` continues where the user has stopped.
    pub fn play(&mut self, item: String, start: Option<f64>) {
        let version = match self.browse.as_ref().map(|browse| &browse.page) {
            Some(Page::Item(detail)) => detail
                .item
                .ready()
                .filter(|details| details.item.id == item)
                .and_then(|details| details.versions.get(detail.version))
                .map(|version| version.id.clone()),
            _ => None,
        };
        if self.player.is_none() {
            self.open_player();
        } else if self.film_here().is_none() {
            self.bring_back();
            // The film is only looked for in the other window, it goes on where it is.
            let same = self
                .player
                .as_ref()
                .and_then(|player| player.details.as_ref())
                .is_some_and(|details| details.item.id == item);
            if same && start.is_none() {
                return;
            }
        }
        self.load_title(item, version, start);
    }

    fn open_player(&mut self) {
        let Some(client) = self.session.client().cloned() else {
            return;
        };
        self.hide_page(&client);

        self.players += 1;
        let id = self.players;
        let ended = self.remote.clone();
        self.reporters += 1;
        let reporter = Worker::start(
            "reports",
            move || Some(client),
            move || {
                ended.post(|app| {
                    app.reporters -= 1;
                    app.show_page_again();
                    app.finish_quitting();
                });
            },
        );
        let keys = self.remote.clone();
        let media_keys = MediaKeys::new(self.window.id(), move |key| {
            keys.post(move |app| app.media_key(id, key));
        });
        self.player = Some(PlayerScreen {
            id,
            pop_out: None,
            screen: Screen::default(),
            surface: None,
            engine: None,
            reporter,
            media_keys,
            attempt: 0,
            details: None,
            next: None,
            previous: None,
            request: PlaybackRequest::default(),
            source: None,
            phase: Phase::Loading,
            converting: false,
            state: PlayerState::default(),
            watch: Watch::default(),
            controls_shown: true,
            panel_shown: false,
            stats_shown: false,
            help_shown: false,
            stats: None,
            comparing: false,
            split: 0.5,
            scrub: None,
            countdown: None,
            offer_hidden: false,
        });
        self.start_engine();
        self.window.set_timer(Timer::Report, REPORT_INTERVAL);
        self.wake_controls();
    }

    /// mpv needs the memory more than pages nobody sees.
    fn hide_page(&mut self, client: &Client) {
        self.release_page();
        self.images.clear();
        self.images.open(client.clone(), self.remote.clone());
        self.release_page_memory();
        self.window.focus();
    }

    /// Moves the film into a window of its own and shows the page again.
    fn pop_out(&mut self) {
        let remote = self.remote.clone();
        let memory = self.store.folder().join("pop-out.json");
        let Some(player) = &mut self.player else {
            return;
        };
        let (Some(surface), None) = (
            player.surface.as_ref().map(Surface::handle),
            &player.pop_out,
        ) else {
            return;
        };
        let id = player.id;
        player.pop_out = PopOut::open(surface, &player.screen, crate::NAME, memory, move |event| {
            remote.post(move |app| app.pop_out_event(id, event))
        });
        if player.pop_out.is_none() {
            return;
        }
        player.panel_shown = false;
        player.help_shown = false;
        player.stats_shown = false;
        player.controls_shown = false;
        self.window.set_fullscreen(false);
        self.window.stop_timer(Timer::Idle);
        self.window.set_title(crate::NAME);
        set_cursor(Cursor::Arrow);
        self.focus_nothing();
        self.place_subtitles();
        self.apply_picture();
        self.arrange_video(true);
        self.show_page_again();
        self.redraw();
    }

    /// Moves the film back into the main window.
    fn bring_back(&mut self) {
        let Some(player) = &mut self.player else {
            return;
        };
        if player.pop_out.take().is_none() {
            return;
        }
        let title = player
            .details
            .as_ref()
            .map(|details| format!("{} - {}", details.item.title, crate::NAME));
        if let Some(client) = self.session.client().cloned() {
            self.hide_page(&client);
        }
        if let Some(title) = title {
            self.window.set_title(&title);
        }
        self.window.show_in_front();
        self.focus_nothing();
        self.arrange_video(true);
        self.apply_picture();
        self.wake_controls();
        self.redraw();
    }

    fn pop_out_event(&mut self, id: u64, event: PopOutEvent) {
        if self
            .player
            .as_ref()
            .is_none_or(|player| player.id != id || player.pop_out.is_none())
        {
            return;
        }
        let action = match event {
            PopOutEvent::Moved => return self.arrange_video(false),
            PopOutEvent::Return => return self.bring_back(),
            PopOutEvent::Seek { seconds } => return self.seek(seconds),
            PopOutEvent::TogglePlay => PlayerAction::TogglePlay,
            PopOutEvent::Skip { seconds } => PlayerAction::Skip(seconds),
            PopOutEvent::Louder { change } => PlayerAction::Louder(change),
            PopOutEvent::ToggleMute => PlayerAction::ToggleMute,
            PopOutEvent::Next => PlayerAction::Next,
            PopOutEvent::Close => PlayerAction::Leave,
        };
        self.player_action(action);
    }

    /// Starts mpv inside a new surface.
    fn start_engine(&mut self) {
        let (Ok(executable), Ok(surface)) = (find_mpv(), Surface::create(self.window)) else {
            return self.fail(self.text.mpv_missing.to_owned());
        };
        let mut config = MpvConfig::new(executable, self.store.folder().join("mpv"));
        config.window = Some(surface.handle());
        config.memory = MemoryProfile::LOW;
        config.adapter = self.adapter.as_ref().map(|adapter| adapter.name.clone());
        let rtx = self.capabilities().rtx;
        let (volume, muted) = (self.settings().volume, self.settings().muted);
        let Some(player) = &mut self.player else {
            return;
        };
        let id = player.id;
        let (events, failure, ended) = (
            self.remote.clone(),
            self.remote.clone(),
            self.remote.clone(),
        );
        player.engine = Some(Worker::start(
            "mpv",
            move || {
                let started = Player::start(&config, rtx, move |event| {
                    events.post(move |app| app.player_event(id, event));
                });
                match started {
                    Ok(player) => {
                        // Not worth failing for.
                        let _ = player.set_volume(volume);
                        let _ = player.set_muted(muted);
                        Some(player)
                    }
                    Err(error) => {
                        failure.post(move |app| {
                            if let Some(player) = app.player.as_mut().filter(|p| p.id == id) {
                                player.engine = None;
                                player.surface = None;
                                app.fail(match error {
                                    maggi_mpv::Error::Missing | maggi_mpv::Error::TooOld(_) => {
                                        app.text.mpv_missing.to_owned()
                                    }
                                    _ => app.text.player_failed.to_owned(),
                                });
                            }
                        });
                        None
                    }
                }
            },
            move || {
                ended.post(move |app| {
                    // The surface may go now, the window of mpv in it is gone.
                    app.closing.retain(|(closed, _)| *closed != id);
                    app.finish_quitting();
                });
            },
        ));
        player.surface = Some(surface);
        self.arrange_video(true);
        self.apply_picture();
    }

    /// Reports the last position and ends mpv in the background.
    pub fn close_player(&mut self) {
        let Some(mut player) = self.player.take() else {
            return;
        };
        let stopped = player.watch.stop();
        player.report(stopped);
        // Gives the surface back first.
        drop(player.pop_out.take());
        if let Some(surface) = player.surface.take() {
            surface.hide();
            self.closing.push((player.id, Some(surface)));
        }
        self.preloader.stopped();
        for timer in [Timer::Idle, Timer::Second, Timer::Report] {
            self.window.stop_timer(timer);
        }
        self.menus.clear();
        self.window.set_fullscreen(false);
        set_cursor(Cursor::Arrow);
        // Dropping the player ends its workers once they are done.
    }

    /// Back to the page. It is loaded once the server knows the last position.
    pub fn leave_player(&mut self) {
        self.close_player();
        self.redraw();
    }

    /// Fits the video into the window. `recheck` also asks for the HDR state.
    pub fn arrange_video(&mut self, recheck: bool) {
        if recheck {
            let window = self
                .player
                .as_ref()
                .and_then(|player| player.pop_out.as_ref())
                .map_or(self.window.id(), PopOut::id);
            self.hdr = display::hdr_active(window);
        }
        let hdr = self.hdr;
        if let Some(player) = &self.player
            && let Some(pop_out) = &player.pop_out
        {
            let size = pop_out.size();
            return player.engine(move |player| {
                player.set_surface(size, hdr);
                Ok(())
            });
        }
        let Some((width, height)) = self.window.size() else {
            return;
        };
        if let Some(player) = &self.player
            && let Some(surface) = &player.surface
        {
            surface.arrange(width, height);
            player.engine(move |player| {
                player.set_surface((width as u32, height as u32), hdr);
                Ok(())
            });
        }
    }

    // --- Loading ---

    fn load_title(&mut self, id: String, version: Option<String>, start: Option<f64>) {
        let settings = self.settings().clone();
        let stored = self.has_film(&id);
        let Some(player) = &mut self.player else {
            return;
        };
        player.details = None;
        player.next = None;
        player.previous = None;
        player.converting = false;
        player.offer_hidden = false;
        self.load(
            move |client| {
                let details = client.item(&id)?;
                let mut request = first_request(&details, version, start, &settings);
                // What is already here plays without the network, so the limit makes no
                // sense for it.
                let usual = details.versions.first().map(|version| &version.id);
                if stored && request.version_id.as_ref() == usual {
                    request.max_bitrate = None;
                }
                let source = client.playback(&request)?;
                Ok((details, request, source))
            },
            |app, (details, request, source)| {
                if app.film_here().is_some() {
                    app.window
                        .set_title(&format!("{} - {}", details.item.title, crate::NAME));
                }
                app.find_neighbours(details.item.clone());
                if let Some(player) = &mut app.player {
                    player.details = Some(details);
                    player.request = request;
                }
                app.show_media();
                app.begin(source);
            },
        );
    }

    /// Loads the same title again with other options, at the same position.
    fn change_request(&mut self, change: impl FnOnce(&mut PlaybackRequest)) {
        let Some(player) = &mut self.player else {
            return;
        };
        change(&mut player.request);
        player.request.start_seconds = player.watch.position;
        let mut request = player.request.clone();
        if player.converting {
            let bitrate = player.source.as_ref().and_then(|s| s.version.bitrate);
            request.max_bitrate = Some(converted_bitrate(bitrate));
        }
        self.load(move |client| client.playback(&request), Self::begin);
    }

    fn load<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(&Client) -> maggi_jellyfin::Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, T) + Send + 'static,
    ) {
        let (Some(client), Some(player)) = (self.session.client().cloned(), &mut self.player)
        else {
            return;
        };
        let stopped = player.watch.stop();
        player.report(stopped);
        player.phase = Phase::Loading;
        if let Some(keys) = &player.media_keys {
            keys.set_playback(Playback::Changing);
        }
        player.countdown = None;
        player.scrub = None;
        player.attempt += 1;
        let current = (player.id, player.attempt);
        player.engine(Player::stop);
        self.redraw();
        self.remote.run(
            move || work(&client),
            move |app, answer| {
                if app
                    .player
                    .as_ref()
                    .is_none_or(|p| (p.id, p.attempt) != current)
                {
                    return;
                }
                match answer {
                    Ok(value) => done(app, value),
                    Err(Error::Unauthorized) => app.session_ended(),
                    Err(error) => app.fail(server_error(app.text, &error)),
                }
                app.redraw();
            },
        );
    }

    fn begin(&mut self, source: PlaybackSource) {
        if self.player.as_ref().is_some_and(|p| p.engine.is_none()) {
            self.start_engine();
        }
        let remote = self.remote.clone();
        let Some(player) = &mut self.player else {
            return;
        };
        if player.engine.is_none() {
            return;
        }
        self.preloader.watching(&source.item_id);
        let is_original = source.method == PlayMethod::Direct;
        let file = is_original.then(|| {
            let (item, version) = (&source.item_id, &source.version_id);
            self.preloader
                .play(item, version, source.version.size_bytes)
        });
        let request = LoadRequest {
            url: file.flatten().map_or_else(
                || source.url.clone(),
                |file| file.to_string_lossy().into_owned(),
            ),
            headers: source.headers.clone(),
            start_seconds: source.start_seconds,
            audio: source.audio_position(),
            subtitles: subtitle_choice(&source),
        };
        let buffer = buffer_bytes(source.version.bitrate);
        player.watch = Watch::new(source.start_seconds);
        player.state.status = Status::Loading;
        player.state.duration_seconds = source.duration_seconds.unwrap_or_default();
        player.state.buffered_seconds = 0.0;
        player.source = Some(Arc::new(source));
        let current = (player.id, player.attempt);
        if let Some(engine) = &player.engine {
            engine.run(move |player| {
                // Without it the limit of the memory profile stays.
                let _ = player.mpv().set("demuxer-max-bytes", buffer);
                if player.load(request).is_err() {
                    remote.post(move |app| {
                        if app
                            .player
                            .as_ref()
                            .is_some_and(|p| (p.id, p.attempt) == current)
                        {
                            app.playback_failed();
                        }
                    });
                } else {
                    // Until here events still belong to the title before.
                    remote.post(move |app| {
                        if let Some(player) = &mut app.player
                            && (player.id, player.attempt) == current
                            && matches!(player.phase, Phase::Loading)
                        {
                            player.phase = Phase::Ready;
                            app.wake_controls();
                            app.redraw();
                        }
                    });
                }
            });
        }
        self.place_subtitles();
    }

    /// Looks for the episodes before and after, also across the ends of a season.
    fn find_neighbours(&mut self, item: MediaItem) {
        let (Some(client), Some(player)) = (self.session.client().cloned(), &self.player) else {
            return;
        };
        let current = (player.id, player.attempt);
        self.remote.run(
            move || {
                (
                    episode_beside(&client, &item, false),
                    episode_beside(&client, &item, true),
                )
            },
            move |app, (previous, next)| {
                if let Some(player) = &mut app.player
                    && (player.id, player.attempt) == current
                {
                    player.previous = previous;
                    player.next = next;
                    app.show_media();
                    app.redraw();
                }
            },
        );
    }

    fn fail(&mut self, message: String) {
        if let Some(player) = &mut self.player {
            let stopped = player.watch.stop();
            player.report(stopped);
            player.phase = Phase::Failed(message);
            player.controls_shown = true;
        }
        // The small window has no room for an explanation.
        self.bring_back();
        self.redraw();
    }

    /// Lets the server convert the file once before giving up.
    fn playback_failed(&mut self) {
        let Some(player) = &mut self.player else {
            return;
        };
        let transcoded = player
            .source
            .as_ref()
            .is_none_or(|source| source.method == PlayMethod::Transcode);
        if player.converting || transcoded {
            self.fail(self.text.playback_failed.to_owned());
        } else {
            player.converting = true;
            self.change_request(|_| {});
        }
    }

    // --- Events of mpv ---

    fn player_event(&mut self, id: u64, event: PlayerEvent) {
        let Some(player) = self.player.as_mut().filter(|player| player.id == id) else {
            return;
        };
        match event {
            PlayerEvent::State(state) => {
                if !matches!(player.phase, Phase::Ready) {
                    player.state.volume = state.volume;
                    player.state.muted = state.muted;
                    return;
                }
                self.preloader.observe(&state);
                player.screen.update(|view| show_state(view, &state));
                let before = std::mem::replace(&mut player.state, state);
                if player.state.status == Status::Error {
                    return self.playback_failed();
                }
                if let Some(keys) = &player.media_keys {
                    keys.set_playback(playback(player.state.status));
                }
                let report = player.watch.observe(&player.state);
                player.report(report);
                if player.state.status != before.status {
                    self.status_changed();
                } else {
                    let resized = player.state.picture != before.picture;
                    let controls_shown = player.controls_shown;
                    if controls_shown {
                        self.redraw_pane(PaneId::Bar);
                    }
                    if resized {
                        self.redraw_pane(PaneId::Panel);
                    }
                }
            }
            PlayerEvent::Log(text) => {
                if cfg!(debug_assertions) {
                    eprintln!("mpv {text}");
                }
            }
            PlayerEvent::Closed => {
                if let Some(surface) = player.surface.take() {
                    self.closing.push((id, Some(surface)));
                }
                player.pop_out = None;
                player.engine = None;
                self.fail(self.text.player_failed.to_owned());
            }
        }
    }

    fn status_changed(&mut self) {
        let autoplay = self.settings().autoplay_next;
        if let Some(player) = &mut self.player {
            player.countdown =
                (player.has_ended() && player.next.is_some() && autoplay).then_some(COUNTDOWN);
            if player.countdown.is_some() {
                self.window.set_timer(Timer::Second, 1000);
            }
        }
        self.wake_controls();
        self.redraw();
    }

    pub fn second(&mut self) {
        let remote = self.remote.clone();
        let Some(player) = &mut self.player else {
            return self.window.stop_timer(Timer::Second);
        };
        if let Some(seconds) = &mut player.countdown {
            *seconds -= 1;
            if *seconds == 0 {
                return self.perform(Action::Player(PlayerAction::Next));
            }
            self.redraw_pane(PaneId::Center);
        } else if player.stats_shown {
            let id = player.id;
            player.engine(move |player| {
                let stats = player.stats()?;
                remote.post(move |app| {
                    if let Some(player) = app.player.as_mut().filter(|player| player.id == id) {
                        player.stats = Some(stats);
                        app.redraw_pane(PaneId::Stats);
                    }
                });
                Ok(())
            });
        } else {
            self.window.stop_timer(Timer::Second);
        }
    }

    pub fn report_progress(&mut self) {
        if let Some(player) = &self.player {
            player.report(player.watch.progress());
        }
    }

    // --- Controls ---

    pub fn wake_controls(&mut self) {
        let Some(player) = self.player.as_mut().filter(|p| p.pop_out.is_none()) else {
            return;
        };
        let was_shown = std::mem::replace(&mut player.controls_shown, true);
        self.window.set_timer(Timer::Idle, IDLE);
        if !was_shown {
            self.place_subtitles();
        }
    }

    /// Keeps the subtitles above the controls while those are visible.
    fn place_subtitles(&self) {
        let Some(player) = &self.player else { return };
        let covered = if player.controls_shown {
            view::BAR / self.full().h.max(view::BAR)
        } else {
            0.0
        };
        let position = f64::from(100.0 * (1.0 - covered));
        player.engine(move |player| player.mpv().set("sub-pos", position));
    }

    pub fn hide_controls(&mut self) {
        let busy = !self.menus.is_empty();
        let Some(player) = self.player.as_mut().filter(|p| p.pop_out.is_none()) else {
            return;
        };
        if busy || player.keeps_controls() {
            return self.window.set_timer(Timer::Idle, IDLE);
        }
        player.controls_shown = false;
        self.place_subtitles();
        set_cursor(self.cursor());
    }

    pub fn player_key(&mut self, code: KeyCode) {
        self.wake_controls();
        if code == KeyCode::Escape {
            self.step_out();
        } else if code == KeyCode::Back {
            self.leave_player();
        } else if let Some(shortcut) = shortcuts::by_key(code) {
            self.shortcut(shortcut);
        }
    }

    pub fn player_character(&mut self, character: char) {
        if let Some(shortcut) = shortcuts::by_character(character) {
            self.wake_controls();
            self.shortcut(shortcut);
        }
    }

    /// Tells the system what is playing.
    fn show_media(&self) {
        if let Some(player) = &self.player {
            let next = player.next.is_some();
            player.screen.update(|view| view.next = next);
        }
        if let Some(player) = &self.player
            && let (Some(keys), Some(details)) = (&player.media_keys, &player.details)
        {
            keys.show(&NowPlaying {
                title: format::full_title(&details.item, self.text.episode_letter),
                subtitle: details.item.series_title.clone().unwrap_or_default(),
                next: player.next.is_some(),
            });
        }
    }

    fn media_key(&mut self, id: u64, key: MediaKey) {
        let Some(player) = self.player.as_ref().filter(|player| player.id == id) else {
            return;
        };
        let action = match key {
            MediaKey::Play if player.is_active() => return,
            MediaKey::Pause if !player.is_active() => return,
            MediaKey::Play | MediaKey::Pause => PlayerAction::TogglePlay,
            MediaKey::Next => PlayerAction::Next,
            MediaKey::Previous => PlayerAction::Previous,
        };
        self.perform(Action::Player(action));
    }

    /// Escape closes what lies on top, the player comes last.
    fn step_out(&mut self) {
        let Some(player) = &mut self.player else {
            return;
        };
        if player.help_shown {
            player.help_shown = false;
        } else if player.panel_shown {
            player.panel_shown = false;
        } else if self.window.is_fullscreen() {
            self.window.set_fullscreen(false);
        } else {
            return self.leave_player();
        }
        self.redraw();
    }

    fn shortcut(&mut self, shortcut: Shortcut) {
        self.perform(Action::Player(match shortcut {
            Shortcut::Play => PlayerAction::TogglePlay,
            Shortcut::Back => PlayerAction::Skip(-5.0),
            Shortcut::Forward => PlayerAction::Skip(5.0),
            Shortcut::BackLong => PlayerAction::Skip(-10.0),
            Shortcut::ForwardLong => PlayerAction::Skip(10.0),
            Shortcut::Louder => PlayerAction::Louder(0.05),
            Shortcut::Quieter => PlayerAction::Louder(-0.05),
            Shortcut::Mute => PlayerAction::ToggleMute,
            Shortcut::Fullscreen => PlayerAction::Fullscreen,
            Shortcut::PopOut => PlayerAction::PopOut,
            Shortcut::Subtitles => PlayerAction::ToggleSubtitles,
            Shortcut::Next => PlayerAction::Next,
            Shortcut::Slower => PlayerAction::Faster(-1),
            Shortcut::Faster => PlayerAction::Faster(1),
            Shortcut::Picture => PlayerAction::TogglePanel,
            Shortcut::Compare => PlayerAction::ToggleCompare,
            Shortcut::Stats => PlayerAction::ToggleStats,
            Shortcut::Help => PlayerAction::ToggleHelp,
        }));
    }

    pub fn player_action(&mut self, action: PlayerAction) {
        self.wake_controls();
        let Some(player) = &mut self.player else {
            return;
        };
        match action {
            PlayerAction::TogglePlay => {
                if player.has_ended() {
                    self.seek(0.0);
                    self.set_playing(true);
                } else {
                    let play = !player.is_active();
                    self.set_playing(play);
                }
            }
            PlayerAction::Skip(seconds) => {
                let target = player.watch.position + seconds;
                self.seek(target);
            }
            PlayerAction::Restart => {
                self.seek(0.0);
                self.set_playing(true);
            }
            PlayerAction::Next => {
                if let Some(next) = player.next.take() {
                    self.load_title(next.id, None, None);
                }
            }
            PlayerAction::Previous => match player.previous.take() {
                Some(previous) if player.watch.position < RESTART_AFTER => {
                    self.load_title(previous.id, None, None);
                }
                previous => {
                    player.previous = previous;
                    self.seek(0.0);
                }
            },
            PlayerAction::Retry => match &player.details {
                Some(_) => {
                    player.converting = false;
                    self.change_request(|_| {});
                }
                // Without details the page behind is the better place to retry.
                None => self.leave_player(),
            },
            PlayerAction::Leave => self.leave_player(),
            PlayerAction::CancelCountdown => player.countdown = None,
            PlayerAction::HideOffer => player.offer_hidden = true,
            PlayerAction::ToggleMute => {
                let muted = !player.state.muted;
                let volume = self.settings().volume;
                self.set_volume(volume, muted);
            }
            PlayerAction::Louder(step) => {
                let volume = self.settings().volume + step;
                self.set_volume((volume.clamp(0.0, 1.0) * 100.0).round() / 100.0, false);
            }
            PlayerAction::Audio(index) => self.select_audio(index),
            PlayerAction::Subtitles(index) => self.select_subtitles(index),
            PlayerAction::ToggleSubtitles => {
                let Some(source) = &player.source else { return };
                let next = match source.subtitle_index {
                    Some(_) => None,
                    None => match source.version.subtitles.first() {
                        Some(track) => Some(track.index),
                        None => return,
                    },
                };
                self.select_subtitles(next);
            }
            PlayerAction::Speed(rate) => player.engine(move |player| player.set_rate(rate)),
            PlayerAction::Faster(steps) => {
                let rate = next_speed(player.state.rate, steps);
                player.engine(move |player| player.set_rate(rate));
            }
            PlayerAction::Quality(limit) => {
                player.converting = false;
                self.change_request(|request| request.max_bitrate = limit);
            }
            PlayerAction::Version(id) => {
                player.converting = false;
                self.change_request(|request| {
                    // The numbers of the tracks belong to the old file.
                    request.version_id = Some(id);
                    request.audio_index = None;
                    request.subtitle = SubtitleSelection::Automatic;
                });
            }
            PlayerAction::Fullscreen => {
                self.window.set_fullscreen(!self.window.is_fullscreen());
            }
            PlayerAction::PopOut => self.pop_out(),
            PlayerAction::TogglePanel => player.panel_shown = !player.panel_shown,
            PlayerAction::ToggleCompare => {
                if self.store.settings.picture.values.engine == Engine::Custom {
                    player.comparing = !player.comparing;
                    self.apply_picture();
                } else {
                    // The driver's picture has nothing to be compared with.
                    player.comparing = true;
                    self.change_picture(|picture| picture.apply_preset("balanced"));
                }
            }
            PlayerAction::ToggleStats => {
                player.stats_shown = !player.stats_shown;
                player.stats = None;
                if player.stats_shown {
                    self.window.set_timer(Timer::Second, 1000);
                }
            }
            PlayerAction::ToggleHelp => player.help_shown = !player.help_shown,
        }
    }

    fn set_playing(&mut self, playing: bool) {
        if let Some(player) = &self.player {
            player.engine(if playing { Player::play } else { Player::pause });
        }
    }

    fn seek(&mut self, seconds: f64) {
        let Some(player) = &mut self.player else {
            return;
        };
        let duration = player.state.duration_seconds;
        if !matches!(player.phase, Phase::Ready) || duration <= 0.0 {
            return;
        }
        let target = seconds.clamp(0.0, duration);
        player.watch.position = target;
        player.state.position_seconds = target;
        player.engine(move |player| player.seek(target));
        player.report(player.watch.progress());
        self.redraw_pane(PaneId::Bar);
    }

    pub fn scrub(&mut self, fraction: f32, done: bool) {
        let Some(player) = &mut self.player else {
            return;
        };
        let target = f64::from(fraction) * player.state.duration_seconds;
        player.scrub = (!done).then_some(target);
        if done {
            self.seek(target);
        }
        self.redraw_pane(PaneId::Bar);
    }

    pub fn set_volume(&mut self, volume: f64, muted: bool) {
        if let Some(player) = &mut self.player {
            player.state.volume = volume;
            player.state.muted = muted;
            player.engine(move |player| {
                player.set_volume(volume)?;
                player.set_muted(muted)
            });
        }
        self.change_settings(|settings| {
            settings.volume = volume;
            settings.muted = muted;
        });
    }

    fn select_audio(&mut self, index: i64) {
        let Some(player) = &mut self.player else {
            return;
        };
        player.request.audio_index = Some(index);
        let position = player.source.as_mut().and_then(|source| {
            let source = Arc::make_mut(source);
            source.audio_index = Some(index);
            source.audio_position()
        });
        match position {
            Some(position) => {
                player.engine(move |player| select_embedded(player, TrackKind::Audio, position));
            }
            None => self.change_request(|_| {}),
        }
    }

    fn select_subtitles(&mut self, index: Option<i64>) {
        let Some(player) = &mut self.player else {
            return;
        };
        player.request.subtitle = index.map_or(SubtitleSelection::Off, SubtitleSelection::Track);
        let Some(source) = &mut player.source else {
            return;
        };
        let source = Arc::make_mut(source);
        source.subtitle_index = index;
        source.subtitle_url = None;
        match source.subtitle_position() {
            Some(position) => {
                player.engine(move |player| select_embedded(player, TrackKind::Subtitle, position));
            }
            None if index.is_none() && source.method == PlayMethod::Direct => {
                player.engine(|player| player.mpv().select_track(TrackKind::Subtitle, None));
            }
            None => self.change_request(|_| {}),
        }
    }

    // --- Picture ---

    /// Hands the picture settings to mpv.
    pub fn apply_picture(&mut self) {
        let values = self.settings().picture.values.clone();
        if let Some(player) = &self.player {
            let custom = values.engine == Engine::Custom;
            let split =
                (player.comparing && custom && player.pop_out.is_none()).then_some(player.split);
            player.engine(move |player| {
                player.set_enhance(values);
                player.set_compare(split);
                Ok(())
            });
        }
    }

    /// `fraction` of the picture, original on the left.
    pub fn set_split(&mut self, fraction: f32) {
        if let Some(player) = &mut self.player {
            player.split = f64::from(fraction);
        }
        self.apply_picture();
        self.redraw_pane(PaneId::Divider);
    }

    /// The part of the window with picture in it, without the black bars.
    pub fn picture_rect(&self) -> Rect {
        let video = self
            .player
            .as_ref()
            .and_then(|player| player.source.as_ref())
            .and_then(|source| source.version.video.as_ref())
            .filter(|video| video.width > 0 && video.height > 0);
        let full = self.full();
        let Some(video) = video else { return full };
        let aspect = video.width as f32 / video.height as f32;
        let values = &self.settings().picture.values;
        let (width, height) = picture::size(values, aspect, (full.w, full.h));
        full.center(width, height).intersect(&full)
    }
}

fn is_near_end(position: f64, duration: f64) -> bool {
    duration > 0.0 && duration - position <= BEFORE_END.min(duration / 10.0)
}

fn show_state(view: &mut maggi_pop_out::View, state: &PlayerState) {
    view.playing = matches!(state.status, Status::Playing | Status::Buffering);
    view.position = state.position_seconds;
    view.duration = state.duration_seconds;
    // Between two episodes the window keeps its shape.
    if let Some(picture) = &state.picture {
        view.aspect = Some(f64::from(picture.source.width) / f64::from(picture.source.height));
    }
}

fn first_request(
    details: &MediaItemDetails,
    version: Option<String>,
    start: Option<f64>,
    settings: &Settings,
) -> PlaybackRequest {
    let version = details
        .versions
        .iter()
        .find(|candidate| Some(&candidate.id) == version.as_ref())
        .or(details.versions.first());
    let (audio_index, subtitle) =
        version.map_or_else(Default::default, |v| tracks::preferred(v, settings));
    PlaybackRequest {
        item_id: details.item.id.clone(),
        version_id: version.map(|version| version.id.clone()),
        audio_index,
        subtitle,
        start_seconds: start.unwrap_or(details.item.position_seconds),
        max_bitrate: settings.max_bitrate,
    }
}

fn subtitle_choice(source: &PlaybackSource) -> SubtitleChoice {
    match (&source.subtitle_url, source.subtitle_position()) {
        (Some(url), _) => SubtitleChoice::External(url.clone()),
        (None, Some(position)) => SubtitleChoice::Embedded(position),
        (None, None) if source.subtitle_index.is_none() => SubtitleChoice::Off,
        (None, None) => SubtitleChoice::Automatic,
    }
}

fn select_embedded(player: &Player, kind: TrackKind, position: usize) -> maggi_mpv::Result<()> {
    let id = player
        .mpv()
        .tracks()?
        .iter()
        .filter(|track| track.kind == kind && !track.external)
        .nth(position)
        .map(|track| track.id);
    match id {
        Some(id) => player.mpv().select_track(kind, Some(id)),
        None => Ok(()),
    }
}

fn playback(status: Status) -> Playback {
    match status {
        Status::Playing | Status::Buffering => Playback::Playing,
        Status::Paused | Status::Ended => Playback::Paused,
        Status::Idle | Status::Loading | Status::Error => Playback::Changing,
    }
}

fn episode_beside(client: &Client, item: &MediaItem, after: bool) -> Option<MediaItem> {
    if item.kind != ItemKind::Episode {
        return None;
    }
    let (series, season) = (item.series_id.as_ref()?, item.season_id.as_ref()?);
    let mut episodes = client.episodes(series, season).ok()?;
    if !after {
        episodes.reverse();
    }
    let mut episodes = episodes.into_iter();
    episodes.by_ref().find(|episode| episode.id == item.id)?;
    episodes.next().or_else(|| {
        let mut seasons = client.seasons(series).ok()?;
        if !after {
            seasons.reverse();
        }
        let mut seasons = seasons.into_iter();
        seasons.by_ref().find(|candidate| candidate.id == *season)?;
        let mut episodes = client.episodes(series, &seasons.next()?.id).ok()?;
        if after {
            episodes.into_iter().next()
        } else {
            episodes.pop()
        }
    })
}

/// Eight seconds of the film, which bridges a hiccup of the network. Most films
/// need far less memory for that than the heaviest ones.
fn buffer_bytes(bitrate: Option<u64>) -> u64 {
    const MIB: u64 = 1 << 20;
    bitrate.map_or(24 * MIB, |rate| rate.clamp(8 * MIB, 64 * MIB))
}

fn converted_bitrate(original: Option<u64>) -> u64 {
    original.map_or(FALLBACK_BITRATE, |rate| FALLBACK_BITRATE.min(rate * 4 / 5))
}

fn next_speed(current: f64, steps: i32) -> f64 {
    let nearest = SPEEDS
        .iter()
        .position(|speed| *speed >= current - 0.01)
        .unwrap_or(SPEEDS.len() - 1);
    let last = SPEEDS.len() as i32 - 1;
    SPEEDS[(nearest as i32 + steps).clamp(0, last) as usize]
}

/// Next to the app. Development builds also use the one of the standard edition.
#[cfg(windows)]
fn find_mpv() -> maggi_mpv::Result<PathBuf> {
    let own = std::env::current_exe()?.with_file_name("mpv.exe");
    // Not even the path of the source folder belongs into a release build.
    #[cfg(debug_assertions)]
    let own = if own.is_file() {
        own
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../desktop/src-tauri/binaries/mpv.exe")
    };
    if own.is_file() {
        Ok(own)
    } else {
        Err(maggi_mpv::Error::Missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_the_next_episode_only_near_the_end() {
        assert!(!is_near_end(0.0, 0.0));
        assert!(!is_near_end(2650.0, 2700.0));
        assert!(is_near_end(2655.0, 2700.0));
        assert!(!is_near_end(80.0, 100.0));
        assert!(is_near_end(90.0, 100.0));
    }

    #[test]
    fn speed_steps_stay_in_range() {
        assert_eq!(next_speed(1.0, 1), 1.25);
        assert_eq!(next_speed(1.0, -1), 0.75);
        assert_eq!(next_speed(2.0, 1), 2.0);
        assert_eq!(next_speed(0.5, -1), 0.5);
        assert_eq!(next_speed(4.0, -1), 1.75);
    }

    #[test]
    fn the_buffer_follows_the_bitrate() {
        assert_eq!(buffer_bytes(Some(2_000_000)), 8 << 20);
        assert_eq!(buffer_bytes(Some(30_000_000)), 30_000_000);
        assert_eq!(buffer_bytes(Some(200_000_000)), 64 << 20);
    }

    #[test]
    fn conversion_stays_below_the_original() {
        assert_eq!(converted_bitrate(None), FALLBACK_BITRATE);
        assert_eq!(converted_bitrate(Some(5_000_000)), 4_000_000);
        assert_eq!(converted_bitrate(Some(60_000_000)), FALLBACK_BITRATE);
    }
}
