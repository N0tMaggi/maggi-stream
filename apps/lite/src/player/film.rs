//! The film as [`maggi_together`] sees it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use maggi_mpv::{Player, Status};
use maggi_together::{Film, FilmStatus};
use serde_json::Value;

use crate::jobs::Link;

/// mpv answers well below a millisecond unless it is stuck.
const PATIENCE: Duration = Duration::from_millis(200);

/// One loaded title. What it asks of mpv goes through the same queue as everything else, so
/// it comes after the load, and closing the player never has to wait for it.
pub struct MpvFilm {
    player: Link<Player>,
    /// False as soon as the player loads something else.
    current: Arc<AtomicBool>,
}

impl MpvFilm {
    pub fn new(player: Link<Player>, current: Arc<AtomicBool>) -> Self {
        Self { player, current }
    }

    fn run(&self, task: impl FnOnce(&Player) -> maggi_mpv::Result<()> + Send + 'static) {
        let current = Arc::clone(&self.current);
        self.player.run(move |player| {
            if current.load(Ordering::Acquire) {
                // Fails when mpv is gone, which arrives as an event of its own.
                drop(task(player));
            }
        });
    }
}

impl Film for MpvFilm {
    /// Asks mpv itself, the state of the player is up to a quarter of a second old.
    fn position(&self) -> Option<f64> {
        let current = Arc::clone(&self.current);
        let position = self.player.ask(
            move |player| {
                let asked = current.load(Ordering::Acquire);
                asked.then(|| player.mpv().get("time-pos").ok()).flatten()
            },
            PATIENCE,
        );
        position.flatten().as_ref().and_then(Value::as_f64)
    }

    fn play(&self) {
        self.run(Player::play);
    }

    fn pause(&self) {
        self.run(Player::pause);
    }

    fn seek(&self, seconds: f64) {
        self.run(move |player| player.seek(seconds));
    }

    fn set_rate(&self, rate: f64) {
        self.run(move |player| player.set_rate(rate));
    }
}

/// `None` for an error, the player may still get the title converted.
pub fn status(status: Status) -> Option<FilmStatus> {
    Some(match status {
        Status::Idle | Status::Loading => FilmStatus::Loading,
        Status::Playing => FilmStatus::Playing,
        Status::Paused => FilmStatus::Paused,
        Status::Buffering => FilmStatus::Buffering,
        Status::Ended => FilmStatus::Ended,
        Status::Error => return None,
    })
}
