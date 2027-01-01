//! A player that behaves like mpv: a paused one does not say that it waits for data, a jump
//! takes a moment, commands act a little later.

use std::sync::{Arc, Mutex};

use crate::events::lock;
use crate::{Film, FilmStatus};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Command {
    Play,
    Pause,
    Seek(f64),
    Rate(f64),
}

#[derive(Debug, Clone)]
pub struct Behaviour {
    pub load_time: f64,
    pub seek_time: f64,
    /// Until a command acts.
    pub latency: f64,
    /// How far from the target a jump ends.
    pub seek_error: f64,
    pub length: f64,
    /// More than 1 for a computer whose sound card runs too fast.
    pub speed: f64,
    pub starts_paused: bool,
    /// Whether it knows its position while it loads. Both kinds of apps exist.
    pub knows_start: bool,
}

impl Default for Behaviour {
    fn default() -> Self {
        Self {
            load_time: 0.8,
            seek_time: 0.1,
            latency: 0.02,
            seek_error: 0.0,
            length: 3600.0,
            speed: 1.0,
            starts_paused: false,
            knows_start: true,
        }
    }
}

struct State {
    how: Behaviour,
    now: f64,
    position: f64,
    paused: bool,
    rate: f64,
    loaded_at: f64,
    busy_until: f64,
    commands: Vec<(f64, Command)>,
    failed: bool,
    ended: bool,
    seeks: u32,
}

#[derive(Clone)]
pub struct TestFilm(Arc<Mutex<State>>);

impl TestFilm {
    pub fn new(now: f64, start: f64, how: Behaviour) -> Self {
        Self(Arc::new(Mutex::new(State {
            now,
            position: start,
            paused: how.starts_paused,
            rate: 1.0,
            loaded_at: now + how.load_time,
            busy_until: 0.0,
            commands: Vec::new(),
            failed: false,
            ended: false,
            seeks: 0,
            how,
        })))
    }

    pub fn stall(&self, seconds: f64) {
        let mut state = lock(&self.0);
        state.busy_until = state.now + seconds;
    }

    /// Like another audio track: everything starts anew at the same position.
    pub fn reload(&self, seconds: f64) {
        let mut state = lock(&self.0);
        state.loaded_at = state.now + seconds;
        state.paused = false;
    }

    pub fn fail(&self) {
        lock(&self.0).failed = true;
    }

    pub fn at(&self) -> f64 {
        lock(&self.0).position
    }

    pub fn rate(&self) -> f64 {
        lock(&self.0).rate
    }

    pub fn seeks(&self) -> u32 {
        lock(&self.0).seeks
    }

    pub fn status(&self) -> FilmStatus {
        let state = lock(&self.0);
        if state.failed {
            FilmStatus::Failed
        } else if state.now < state.loaded_at {
            FilmStatus::Loading
        } else if state.ended {
            FilmStatus::Ended
        } else if state.paused {
            FilmStatus::Paused
        } else if state.now < state.busy_until {
            FilmStatus::Buffering
        } else {
            FilmStatus::Playing
        }
    }

    pub fn advance(&self, now: f64) {
        let status = self.status();
        let mut state = lock(&self.0);
        let passed = now - state.now;
        state.now = now;
        if status == FilmStatus::Playing {
            state.position += passed * state.rate * state.how.speed;
            if state.position >= state.how.length {
                state.position = state.how.length;
                state.ended = true;
            }
        }
        if now < state.loaded_at {
            return;
        }
        while state.commands.first().is_some_and(|(at, _)| *at <= now) {
            match state.commands.remove(0).1 {
                Command::Play => state.paused = false,
                Command::Pause => state.paused = true,
                Command::Rate(rate) => state.rate = rate,
                Command::Seek(to) => {
                    state.position = (to + state.how.seek_error).clamp(0.0, state.how.length);
                    // A jump does not bring the data any sooner.
                    state.busy_until = state.busy_until.max(now + state.how.seek_time);
                    state.seeks += 1;
                    state.ended = false;
                }
            }
        }
    }

    fn command(&self, command: Command) {
        let mut state = lock(&self.0);
        let at = state.now + state.how.latency;
        state.commands.push((at, command));
    }
}

impl Film for TestFilm {
    fn position(&self) -> Option<f64> {
        let knows = lock(&self.0).how.knows_start || self.status() != FilmStatus::Loading;
        knows.then(|| self.at())
    }

    fn play(&self) {
        self.command(Command::Play);
    }

    fn pause(&self) {
        self.command(Command::Pause);
    }

    fn seek(&self, seconds: f64) {
        self.command(Command::Seek(seconds));
    }

    fn set_rate(&self, rate: f64) {
        self.command(Command::Rate(rate));
    }
}
