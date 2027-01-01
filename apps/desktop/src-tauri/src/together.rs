//! Connects the player with the people who watch the same film elsewhere.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use maggi_mpv::{Player, PlayerState, Status};
use maggi_together::{Event, Film, FilmStatus, Together};
use tauri::ipc::Channel;

/// Where the page listens. Empty until it has asked for it.
#[derive(Clone, Default)]
pub struct GroupPage(Arc<Mutex<Option<Channel<Event>>>>);

impl GroupPage {
    pub fn listen(&self, events: Channel<Event>) {
        *lock(&self.0) = Some(events);
    }

    pub fn send(&self, event: Event) {
        let page = lock(&self.0).clone();
        if let Some(page) = page {
            // Fails only when the page is gone.
            let _ = page.send(event);
        }
    }
}

/// What the group knows about one player. [`Together`] calls [`GroupFilm`] from its own
/// threads, so nothing in here calls it while `loaded` is locked.
pub struct GroupPlayer {
    together: Together,
    loaded: Arc<Mutex<Loaded>>,
    /// Keeps the news in order. Never taken by [`GroupFilm`].
    telling: Mutex<()>,
}

impl GroupPlayer {
    pub fn new(together: Together) -> Self {
        Self {
            together,
            loaded: Arc::default(),
            telling: Mutex::default(),
        }
    }

    /// Runs `load`, which makes the player load this title.
    pub fn load<E>(
        &self,
        player: &Arc<Player>,
        item_id: &str,
        start_seconds: f64,
        load: impl FnOnce() -> Result<(), E>,
    ) -> Result<(), E> {
        {
            let _telling = lock(&self.telling);
            let Some(number) = lock(&self.loaded).begin(start_seconds) else {
                return load();
            };
            let film = GroupFilm {
                number,
                player: Arc::downgrade(player),
                loaded: Arc::clone(&self.loaded),
            };
            self.together.attach(item_id, Arc::new(film));
        }
        let result = load();
        if result.is_err() {
            self.tell(Loaded::fail);
        } else if lock(&self.loaded).wants_pause.take() == Some(true) {
            // mpv starts every film, also when the group has paused meanwhile.
            let _ = player.pause();
        }
        result
    }

    /// Follows the player.
    pub fn observe(&self, state: &PlayerState) {
        self.tell(|loaded| loaded.observe(state));
    }

    /// mpv has ended by itself.
    pub fn stopped(&self) {
        self.tell(Loaded::fail);
    }

    /// The player is being closed. What it still reports does not count any more.
    pub fn close(&self) {
        let _telling = lock(&self.telling);
        // Also without a film: the group may be waiting for the one it has asked for.
        let first_time = lock(&self.loaded).close();
        if first_time {
            self.together.detach();
        }
    }

    fn tell(&self, news: impl FnOnce(&mut Loaded) -> Option<FilmStatus>) {
        let _telling = lock(&self.telling);
        let status = news(&mut lock(&self.loaded));
        if let Some(status) = status {
            self.together.film_changed(status);
        }
    }
}

/// The film that was loaded last.
#[derive(Default)]
struct Loaded {
    /// Counts the films, 0 before the first one.
    number: u32,
    closed: bool,
    start_seconds: f64,
    /// What mpv has reported last, no matter for which film.
    seen: Option<FilmStatus>,
    /// mpv still reports about the film before.
    replacing: bool,
    told: Option<FilmStatus>,
    /// The position mpv had when the film was ready. It may belong to the film before.
    first_position: Option<f64>,
    /// The last wish of the group while mpv gets the address of the film.
    wants_pause: Option<bool>,
}

impl Loaded {
    /// Returns the number of the film, or `None` when the player is closed.
    fn begin(&mut self, start_seconds: f64) -> Option<u32> {
        if self.closed {
            return None;
        }
        self.number += 1;
        self.start_seconds = start_seconds;
        self.replacing = self.seen.is_some_and(|seen| seen != FilmStatus::Loading);
        self.told = Some(FilmStatus::Loading);
        self.first_position = None;
        self.wants_pause = None;
        Some(self.number)
    }

    /// Returns what is new for the group.
    fn observe(&mut self, state: &PlayerState) -> Option<FilmStatus> {
        let status = film_status(state.status);
        self.seen = Some(status);
        if self.closed || self.number == 0 {
            return None;
        }
        if status == FilmStatus::Loading {
            self.replacing = false;
        } else if self.replacing {
            return None;
        }
        if self.told == Some(FilmStatus::Loading) {
            self.first_position = Some(state.position_seconds);
        } else if self.first_position != Some(state.position_seconds) {
            self.first_position = None;
        }
        self.change(status)
    }

    fn fail(&mut self) -> Option<FilmStatus> {
        if self.closed || self.number == 0 {
            return None;
        }
        self.change(FilmStatus::Failed)
    }

    fn change(&mut self, status: FilmStatus) -> Option<FilmStatus> {
        (self.told.replace(status) != Some(status)).then_some(status)
    }

    /// Returns whether the player was still open.
    fn close(&mut self) -> bool {
        !std::mem::replace(&mut self.closed, true)
    }

    /// `reported` is the newest position of mpv.
    fn position(&self, reported: f64) -> Option<f64> {
        match self.told {
            None | Some(FilmStatus::Failed) => None,
            Some(FilmStatus::Loading) => Some(self.start_seconds),
            Some(_) if self.first_position == Some(reported) => Some(self.start_seconds),
            Some(_) => Some(reported),
        }
    }
}

fn film_status(status: Status) -> FilmStatus {
    match status {
        // mpv is idle for a moment between two films.
        Status::Idle | Status::Loading => FilmStatus::Loading,
        Status::Playing => FilmStatus::Playing,
        Status::Paused => FilmStatus::Paused,
        Status::Buffering => FilmStatus::Buffering,
        Status::Ended => FilmStatus::Ended,
        Status::Error => FilmStatus::Failed,
    }
}

/// One film of the player. Does nothing once another one has been loaded.
struct GroupFilm {
    number: u32,
    /// The group must not keep mpv alive, its window belongs to the app.
    player: Weak<Player>,
    loaded: Arc<Mutex<Loaded>>,
}

impl GroupFilm {
    fn player(&self) -> Option<Arc<Player>> {
        let loaded = lock(&self.loaded);
        (!loaded.closed && loaded.number == self.number)
            .then(|| self.player.upgrade())
            .flatten()
    }

    fn set_paused(&self, paused: bool) {
        let Some(player) = self.player() else { return };
        lock(&self.loaded).wants_pause = Some(paused);
        // A player that fails says so in its state.
        let _ = if paused {
            player.pause()
        } else {
            player.play()
        };
    }
}

impl Film for GroupFilm {
    /// mpv reports the time of every picture, so asking it would not be more exact.
    fn position(&self) -> Option<f64> {
        let reported = self.player()?.state().position_seconds;
        lock(&self.loaded).position(reported)
    }

    fn play(&self) {
        self.set_paused(false);
    }

    fn pause(&self) {
        self.set_paused(true);
    }

    fn seek(&self, seconds: f64) {
        if let Some(player) = self.player() {
            let _ = player.seek(seconds);
        }
    }

    fn set_rate(&self, rate: f64) {
        if let Some(player) = self.player() {
            let _ = player.set_rate(rate);
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(status: Status, position_seconds: f64) -> PlayerState {
        PlayerState {
            status,
            position_seconds,
            ..Default::default()
        }
    }

    #[test]
    fn only_changes_are_told() {
        let mut film = Loaded::default();
        assert_eq!(film.observe(&state(Status::Idle, 0.0)), None);
        assert_eq!(film.begin(60.0), Some(1));
        assert_eq!(film.observe(&state(Status::Loading, 60.0)), None);
        let playing = Some(FilmStatus::Playing);
        assert_eq!(film.observe(&state(Status::Playing, 60.0)), playing);
        assert_eq!(film.observe(&state(Status::Playing, 60.3)), None);
        let paused = Some(FilmStatus::Paused);
        assert_eq!(film.observe(&state(Status::Paused, 60.4)), paused);
        assert_eq!(film.fail(), Some(FilmStatus::Failed));
        assert_eq!(film.position(60.4), None);
    }

    #[test]
    fn the_film_before_says_nothing_about_the_next_one() {
        let mut film = Loaded::default();
        film.begin(0.0);
        film.observe(&state(Status::Loading, 0.0));
        film.observe(&state(Status::Playing, 900.0));
        assert_eq!(film.begin(30.0), Some(2));
        assert_eq!(film.observe(&state(Status::Playing, 900.1)), None);
        assert_eq!(film.position(900.1), Some(30.0));
        // The state is new, but the position is still the old one for a moment.
        assert_eq!(film.observe(&state(Status::Idle, 900.1)), None);
        let playing = Some(FilmStatus::Playing);
        assert_eq!(film.observe(&state(Status::Playing, 900.1)), playing);
        assert_eq!(film.position(900.1), Some(30.0));
        assert_eq!(film.position(30.04), Some(30.04));
        // Somebody may jump to exactly that position later.
        film.observe(&state(Status::Playing, 30.04));
        assert_eq!(film.position(900.1), Some(900.1));
    }

    #[test]
    fn loading_again_at_once_still_gets_ready() {
        let mut film = Loaded::default();
        film.begin(5.0);
        film.observe(&state(Status::Loading, 5.0));
        film.begin(5.0);
        // mpv does not report the same state twice.
        let playing = Some(FilmStatus::Playing);
        assert_eq!(film.observe(&state(Status::Playing, 5.0)), playing);
    }

    #[test]
    fn a_closed_player_is_silent() {
        let mut film = Loaded::default();
        // The group hears of it also when nothing was loaded yet.
        assert!(Loaded::default().close());
        film.begin(0.0);
        assert!(film.close());
        assert!(!film.close());
        assert_eq!(film.fail(), None);
        assert_eq!(film.observe(&state(Status::Playing, 1.0)), None);
        assert_eq!(film.begin(0.0), None);
    }
}
