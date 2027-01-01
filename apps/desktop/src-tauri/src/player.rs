//! The one player of the app: surface, mpv process and what they need to know
//! about the window.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak, mpsc};

use maggi_media_keys::{MediaKey, MediaKeys, NowPlaying, Playback};
use maggi_mpv::display::{self, NvidiaAdapter};
use maggi_mpv::{MpvConfig, Player, PlayerEvent, PlayerState, Status};
use maggi_pop_out::{PopOut, Screen};
use maggi_preload::Preloader;
use maggi_together::Together;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{Manager, WebviewWindow};

use crate::captions::Captions;
use crate::error::{CommandError, Result};
use crate::platform;
use crate::surface::{self, Insets, Surface};
use crate::together::GroupPlayer;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PageEvent {
    State {
        state: PlayerState,
    },
    /// RTX HDR has become possible or impossible.
    Capabilities,
    /// A media key, `play`, `pause`, `next` or `previous`.
    Key {
        key: &'static str,
    },
    /// Something has been done in the window of its own.
    PopOut {
        event: maggi_pop_out::Event,
    },
    /// mpv has ended without being asked to.
    Closed,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub rtx_super_resolution: bool,
    pub rtx_hdr: bool,
}

/// Lives in Tauri's state. Commands name the player they mean by id, so a late
/// command of a closed player cannot hit its successor.
pub struct PlayerHost {
    adapter: Option<NvidiaAdapter>,
    hdr: AtomicBool,
    next_id: AtomicU32,
    active: Mutex<Option<Active>>,
}

struct Active {
    id: u32,
    player: Arc<Player>,
    group: Arc<GroupPlayer>,
    /// Holds the player as well, so it goes first.
    captions: Option<Captions>,
    media_keys: Option<Arc<MediaKeys>>,
    screen: Screen,
    /// Has the surface inside while it exists. Dropped on the main thread only.
    pop_out: Option<PopOut>,
    /// Dropped on the main thread only.
    surface: Surface,
    monitor: isize,
    events: Channel<PageEvent>,
}

impl PlayerHost {
    pub fn new() -> Self {
        Self {
            adapter: display::nvidia_adapter(),
            hdr: AtomicBool::new(false),
            next_id: AtomicU32::new(1),
            active: Mutex::new(None),
        }
    }

    pub fn capabilities(&self) -> Capabilities {
        let rtx = self.adapter.as_ref().is_some_and(|a| a.rtx);
        Capabilities {
            rtx_super_resolution: rtx,
            rtx_hdr: rtx && self.hdr.load(Ordering::Relaxed),
        }
    }

    pub fn get(&self, id: u32) -> Result<Arc<Player>> {
        Ok(self.get_with_group(id)?.0)
    }

    pub fn get_with_group(&self, id: u32) -> Result<(Arc<Player>, Arc<GroupPlayer>)> {
        self.lock()
            .as_ref()
            .filter(|active| active.id == id)
            .map(|active| (Arc::clone(&active.player), Arc::clone(&active.group)))
            .ok_or_else(|| CommandError::new("unknown", "The player has been closed."))
    }

    /// Replaces what makes subtitles for the player with this id.
    pub fn set_captions(&self, id: u32, captions: Option<Captions>) {
        // Outside of the lock, because ending them takes a moment.
        let _previous = match self.lock().as_mut() {
            Some(active) if active.id == id => std::mem::replace(&mut active.captions, captions),
            _ => captions,
        };
    }

    pub fn show_media(&self, id: u32, playing: &NowPlaying) {
        if let Some(active) = self.lock().as_ref().filter(|active| active.id == id) {
            active.screen.update(|view| view.next = playing.next);
            if let Some(keys) = &active.media_keys {
                keys.show(playing);
            }
        }
    }

    /// Moves the film into a window of its own, or back into the app.
    pub fn set_pop_out(&self, window: &WebviewWindow, id: u32, open: bool) {
        let Ok(memory) = window.path().app_local_data_dir() else {
            return;
        };
        let app = window.clone();
        self.update(window, move |active| {
            if active.id != id || active.pop_out.is_some() == open {
                return;
            }
            active.pop_out = None;
            if !open {
                return;
            }
            let events = active.events.clone();
            active.pop_out = PopOut::open(
                active.surface.handle(),
                &active.screen,
                "maggi-stream",
                memory.join("pop-out.json"),
                move |event| pop_out_event(&app, &events, event),
            );
            if active.pop_out.is_none() {
                let event = maggi_pop_out::Event::Return;
                let _ = active.events.send(PageEvent::PopOut { event });
            }
        });
    }

    pub fn is_open(&self) -> bool {
        self.lock().is_some()
    }

    /// Replaces a player that is still open.
    pub fn open(&self, window: &WebviewWindow, events: Channel<PageEvent>) -> Result<u32> {
        self.close(window, None);
        let scale = window.scale_factor()?;
        let owner = window.as_ref().window();
        let (parent, surface, size) = on_main_thread(window, move || {
            let parent = platform::window_id(&owner)?;
            let mut surface = Surface::create(parent)?;
            let size = surface.arrange(scale);
            Some((parent, surface, size))
        })?
        .ok_or_else(|| CommandError::new("unknown", "The video surface could not be created."))?;

        let hdr = display::hdr_active(parent);
        self.hdr.store(hdr, Ordering::Relaxed);
        let page = events.clone();
        let media_keys = MediaKeys::new(parent, move |key| {
            // Fails only when the page is gone.
            let _ = page.send(PageEvent::Key {
                key: match key {
                    MediaKey::Play => "play",
                    MediaKey::Pause => "pause",
                    MediaKey::Next => "next",
                    MediaKey::Previous => "previous",
                },
            });
        })
        .map(Arc::new);
        // A player that is ending must not hold on to the keys of the next one.
        let status_keys = media_keys.as_ref().map(Arc::downgrade);
        let screen = Screen::default();
        let shown = screen.clone();
        let page = events.clone();
        let app = window.app_handle().clone();
        let group = Arc::new(GroupPlayer::new(window.state::<Together>().inner().clone()));
        let told = Arc::clone(&group);
        let started = self.start_mpv(window, surface.handle(), move |event| {
            let message = match event {
                PlayerEvent::State(state) => {
                    if let Some(keys) = status_keys.as_ref().and_then(Weak::upgrade) {
                        keys.set_playback(playback(state.status));
                    }
                    app.state::<Preloader>().observe(&state);
                    told.observe(&state);
                    shown.update(|view| show_state(view, &state));
                    PageEvent::State { state }
                }
                PlayerEvent::Closed => {
                    told.stopped();
                    PageEvent::Closed
                }
                PlayerEvent::Log(text) => {
                    if cfg!(debug_assertions) {
                        eprintln!("mpv {text}");
                    }
                    return;
                }
            };
            // Fails only when the page is gone.
            let _ = page.send(message);
        });
        let player = match started {
            Ok(player) => player,
            Err(error) => {
                on_main_thread(window, move || drop(surface))?;
                return Err(error);
            }
        };
        player.set_surface(size, hdr);

        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let monitor = surface::monitor(parent);
        let previous = self.lock().replace(Active {
            id,
            player: Arc::new(player),
            group,
            captions: None,
            media_keys,
            screen,
            pop_out: None,
            surface,
            monitor,
            events,
        });
        self.dispose(window, previous);
        self.update(window, |active| active.surface.show());
        Ok(id)
    }

    /// Closes the player with this id, or any player for `None`. Returns whether there was one.
    pub fn close(&self, window: &WebviewWindow, id: Option<u32>) -> bool {
        let active = self
            .lock()
            .take_if(|active| id.is_none_or(|id| id == active.id));
        let was_open = active.is_some();
        self.dispose(window, active);
        was_open
    }

    /// Closes the player before the main window goes. Call on the main thread.
    pub fn shut_down(&self) {
        let active = self.lock().take();
        if let Some(Active {
            player,
            group,
            captions,
            pop_out,
            surface,
            ..
        }) = active
        {
            group.close();
            drop(captions);
            drop(player);
            drop(pop_out);
            drop(surface);
        }
    }

    pub fn set_insets(&self, window: &WebviewWindow, id: u32, insets: Insets) {
        self.update(window, move |active| {
            if active.id == id {
                active.surface.set_insets(insets);
            }
        });
    }

    /// Follows size, scale and monitor of the window. Call on the main thread.
    pub fn window_changed(&self, window: &tauri::Window, recheck_display: bool) {
        let Some(parent) = platform::window_id(window) else {
            return;
        };
        let scale = window.scale_factor().unwrap_or(1.0);
        let mut guard = self.lock();
        let Some(active) = guard.as_mut() else { return };
        // The film may be on another monitor than the app.
        let (place, size) = match &active.pop_out {
            Some(pop_out) => (pop_out.id(), pop_out.size()),
            None => (parent, active.surface.arrange(scale)),
        };
        let monitor = surface::monitor(place);
        let mut hdr = self.hdr.load(Ordering::Relaxed);
        if recheck_display || monitor != active.monitor {
            active.monitor = monitor;
            let now = display::hdr_active(place);
            if self.hdr.swap(now, Ordering::Relaxed) != now {
                let _ = active.events.send(PageEvent::Capabilities);
            }
            hdr = now;
        }
        active.player.set_surface(size, hdr);
    }

    fn update(&self, window: &WebviewWindow, change: impl FnOnce(&mut Active) + Send + 'static) {
        let app = window.app_handle().clone();
        // Fails only while the app shuts down.
        let _ = window.run_on_main_thread(move || {
            let host = app.state::<Self>();
            if let Some(active) = host.lock().as_mut() {
                change(active);
            }
            if let Some(window) = app.get_webview_window("main") {
                host.window_changed(&window.as_ref().window(), false);
            }
        });
    }

    fn dispose(&self, window: &WebviewWindow, active: Option<Active>) {
        let Some(Active {
            player,
            group,
            captions,
            pop_out,
            surface,
            ..
        }) = active
        else {
            return;
        };
        group.close();
        drop(captions);
        // mpv first, its window is a child of the surface.
        drop(player);
        let _ = window.run_on_main_thread(move || {
            drop(pop_out);
            drop(surface);
        });
    }

    fn start_mpv(
        &self,
        window: &WebviewWindow,
        surface: isize,
        on_event: impl Fn(PlayerEvent) + Send + 'static,
    ) -> Result<Player> {
        let (mpv, cache) = mpv_paths(window)?;
        let mut config = MpvConfig::new(mpv, cache);
        config.window = Some(surface);
        config.adapter = self.adapter.as_ref().map(|a| a.name.clone());
        let rtx = self.adapter.as_ref().is_some_and(|a| a.rtx);
        Ok(Player::start(&config, rtx, on_event)?)
    }

    fn lock(&self) -> MutexGuard<'_, Option<Active>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }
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

/// Runs on the main thread.
fn pop_out_event(window: &WebviewWindow, page: &Channel<PageEvent>, event: maggi_pop_out::Event) {
    match event {
        maggi_pop_out::Event::Moved => {
            let host = window.state::<PlayerHost>();
            return host.window_changed(&window.as_ref().window(), false);
        }
        // The app may be minimised or behind other windows.
        maggi_pop_out::Event::Return => {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
        _ => {}
    }
    // Fails only when the page is gone.
    let _ = page.send(PageEvent::PopOut { event });
}

fn playback(status: Status) -> Playback {
    match status {
        Status::Playing | Status::Buffering => Playback::Playing,
        Status::Paused | Status::Ended => Playback::Paused,
        Status::Idle | Status::Loading | Status::Error => Playback::Changing,
    }
}

/// The program and its cache folder.
pub fn mpv_paths(window: &WebviewWindow) -> Result<(PathBuf, PathBuf)> {
    let app = window.app_handle();
    Ok((platform::mpv(app)?, app.path().app_cache_dir()?.join("mpv")))
}

/// The headers mpv needs for the signed-in server.
pub fn headers(client: &maggi_jellyfin::Client) -> BTreeMap<String, String> {
    BTreeMap::from([("Authorization".to_owned(), client.authorization())])
}

/// Windows belong to the thread that creates them, which must run a message loop.
fn on_main_thread<T: Send + 'static>(
    window: &WebviewWindow,
    task: impl FnOnce() -> T + Send + 'static,
) -> Result<T> {
    let (sender, receiver) = mpsc::sync_channel(1);
    window.run_on_main_thread(move || {
        let _ = sender.send(task());
    })?;
    receiver
        .recv()
        .map_err(|_| CommandError::new("unknown", "The app is shutting down."))
}
