//! Moves the film of this app: runs the orders of the group at their time, prepares the film
//! at a position before telling the group that it is ready, and keeps it in step.
//!
//! Gets the time with every call, so that tests can simulate it. All calls come from one
//! thread and may reach into the player of the app, so no lock may be held around them.

use std::sync::Arc;

use maggi_jellyfin::time::TICKS_PER_SECOND;

use crate::drift::{Drift, Step};
use crate::message::{Order, OrderKind, seconds, ticks};
use crate::{Film, FilmStatus};

const fn ms(value: i64) -> i64 {
    value * (TICKS_PER_SECOND / 1000)
}

/// A stall shorter than this is not worth stopping everybody.
const STALL: i64 = ms(600);
/// Jumping takes a moment by itself.
const STALL_AFTER_ACTION: i64 = ms(1500);
/// The first moments after a start or a jump say nothing about the difference.
const SETTLE: i64 = ms(1500);
const SAMPLE_EVERY: i64 = ms(250);
/// Starting with a larger difference begins with a jump, smaller ones are caught up.
const START_JUMP: f64 = 0.25;
/// Half of what the server accepts, in seconds.
const NEAR: f64 = 0.3;
/// Closer than this needs no further jump, in seconds.
const EXACT: f64 = 0.08;
const TRIES: u8 = 3;
/// A planned order further away than this comes from a broken clock.
const LATEST: i64 = 30 * TICKS_PER_SECOND;

#[derive(Debug, Clone, Copy)]
pub struct Now {
    /// Runs forward without jumps.
    pub local: i64,
    pub server: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wake {
    /// Local time.
    pub at: i64,
    /// For an order, where every millisecond counts.
    pub exact: bool,
}

/// What the group has to hear. Positions are in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    Buffering(i64),
    Ready(i64),
    /// The server does not accept any position of this film. The others must not wait forever.
    Hopeless,
    /// The film is over or broken and the group wants to see it again.
    Reopen,
}

/// Brings the film to the target. A paused player does not say whether it has the data for a
/// new position, so the film plays for a moment and is then paused and put right.
struct LineUp {
    stage: Stage,
    /// When the stage or its last attempt began.
    at: i64,
    tries: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Waits for the data that it has before anything else.
    Recover,
    Seek,
    Play,
    Hold {
        corrected: bool,
    },
}

pub struct Player {
    film: Option<Arc<dyn Film>>,
    /// The film is the title of the group.
    follows: bool,
    status: FilmStatus,
    status_at: i64,
    /// When this code last moved the film.
    acted_at: i64,
    order: Option<Order>,
    order_done: bool,
    /// Where the group is while it does not play, in ticks.
    target: i64,
    line_up: Option<LineUp>,
    /// The server waits for a sign that this film is ready.
    owes_ready: bool,
    was_ready: bool,
    last_seek: Option<i64>,
    /// How often the server refused the position of this film.
    refused: u8,
    /// The group has started without waiting for this film.
    excused: bool,
    repairs: u8,
    rate: f64,
    drift: Drift,
    sample_at: i64,
    /// How long a jump takes, in seconds. Measured after every jump.
    lead: f64,
    jumped: bool,
    /// Without a connection nobody waits for this film.
    online: bool,
    said: Vec<Said>,
}

impl Player {
    pub fn new() -> Self {
        Self {
            film: None,
            follows: false,
            status: FilmStatus::Loading,
            status_at: 0,
            acted_at: i64::MIN / 2,
            order: None,
            order_done: false,
            target: 0,
            line_up: None,
            owes_ready: false,
            was_ready: false,
            last_seek: None,
            refused: 0,
            excused: false,
            repairs: 0,
            rate: 1.0,
            drift: Drift::default(),
            sample_at: 0,
            lead: 0.1,
            jumped: false,
            online: true,
            said: Vec::new(),
        }
    }

    pub fn take_said(&mut self) -> Vec<Said> {
        std::mem::take(&mut self.said)
    }

    pub fn status(&self) -> FilmStatus {
        self.status
    }

    pub fn has_film(&self) -> bool {
        self.film.is_some()
    }

    pub fn follows(&self) -> bool {
        self.follows
    }

    pub fn position(&self) -> Option<f64> {
        let position = self.film.as_ref()?.position()?;
        position.is_finite().then_some(position)
    }

    /// Seconds where the group is now.
    pub fn expected(&self, now: Now) -> f64 {
        match &self.order {
            Some(order) if order.kind == OrderKind::Play => {
                seconds(order.position + (now.server - order.when).max(0))
            }
            _ => seconds(self.target),
        }
    }

    /// Nothing is under way, and the group should be playing or paused.
    pub fn is_settled(&self) -> bool {
        self.follows && self.line_up.is_none() && !self.owes_ready
    }

    pub fn runs(&self) -> bool {
        self.order_done && self.wants_play()
    }

    fn wants_play(&self) -> bool {
        matches!(&self.order, Some(order) if order.kind == OrderKind::Play)
    }

    // --- The app ---

    pub fn attach(&mut self, now: Now, film: Arc<dyn Film>, follows: bool) {
        self.set_rate(1.0);
        self.film = Some(film);
        self.rate = 1.0;
        self.follows = follows;
        self.status = FilmStatus::Loading;
        self.status_at = now.local;
        self.load_again();
    }

    pub fn detach(&mut self) {
        self.set_rate(1.0);
        self.film = None;
        self.status = FilmStatus::Loading;
        self.unfollow();
    }

    /// Leaves the film alone from now on. Orders are still remembered.
    pub fn unfollow(&mut self) {
        self.set_rate(1.0);
        self.stop_line_up();
        self.follows = false;
    }

    /// Lining up plays a paused film for a moment.
    fn stop_line_up(&mut self) {
        if let Some(film) = self.film.as_ref().filter(|_| self.follows)
            && self.line_up.is_some()
        {
            film.pause();
        }
        self.line_up = None;
    }

    /// The film goes on without the group.
    pub fn release(&mut self, play: bool) {
        let followed = self.follows;
        self.unfollow();
        if play && followed {
            self.resume();
        }
    }

    pub fn set_online(&mut self, online: bool) {
        self.online = online;
    }

    /// The film belongs to the group, but the group cannot be asked.
    pub fn order_alone(&mut self, now: Now, play: bool, position: i64) {
        self.owes_ready = false;
        self.line_up = None;
        self.order(
            now,
            Order {
                kind: if play {
                    OrderKind::Play
                } else {
                    OrderKind::Pause
                },
                when: now.server,
                position,
                playlist_item: String::new(),
                emitted: now.server,
            },
        );
    }

    /// Starts a film again that has ended, without asking the group.
    pub fn restart(&mut self, now: Now, seconds: f64) {
        self.order_alone(now, true, ticks(seconds));
        if let Some(film) = &self.film {
            self.acted_at = now.local;
            film.seek(seconds);
            film.play();
        }
    }

    /// The film has nothing to do with the group.
    pub fn move_alone(&mut self, now: Now, play: bool, seconds: f64) {
        let Some(film) = self.film.clone() else {
            return;
        };
        if self
            .position()
            .is_none_or(|at| (at - seconds).abs() > EXACT)
        {
            film.seek(seconds);
        }
        if play {
            film.play();
        } else {
            self.pause(now);
        }
    }

    pub fn pause(&mut self, now: Now) {
        if let Some(film) = self.film.clone() {
            self.acted_at = now.local;
            film.pause();
        }
    }

    pub fn resume(&self) {
        let over = matches!(self.status, FilmStatus::Ended | FilmStatus::Failed);
        if let Some(film) = self.film.as_ref().filter(|_| !over) {
            film.play();
        }
    }

    pub fn changed(&mut self, now: Now, status: FilmStatus) {
        if status == self.status {
            return;
        }
        self.status = status;
        self.status_at = now.local;
        match status {
            // Another audio track, for example.
            FilmStatus::Loading => self.load_again(),
            FilmStatus::Playing => self.excused = false,
            FilmStatus::Ended | FilmStatus::Failed => {
                self.line_up = None;
                self.set_rate(1.0);
            }
            FilmStatus::Paused | FilmStatus::Buffering => {}
        }
        self.tick(now);
    }

    /// What was done to the film before is lost.
    fn load_again(&mut self) {
        self.order_done = false;
        self.line_up = None;
        self.drift.reset();
        self.jumped = false;
    }

    // --- The group ---

    /// The group starts a title at this position and waits until everybody is ready. `follows`
    /// if the film of the app is this title already.
    pub fn new_title(&mut self, start: i64, follows: bool) {
        self.set_rate(1.0);
        self.follows = follows;
        self.order = None;
        self.order_done = false;
        self.target = start;
        self.line_up = None;
        self.owes_ready = true;
        self.was_ready = false;
        self.last_seek = None;
        self.refused = 0;
        self.excused = false;
        self.repairs = 0;
    }

    /// The film in the player is the title of the group.
    pub fn follow(&mut self) {
        self.follows = true;
        // The user may have watched it at another speed.
        if let Some(film) = &self.film {
            film.set_rate(1.0);
        }
        self.rate = 1.0;
    }

    /// The server may be waiting for this film. To be told once it is ready.
    pub fn owe(&mut self) {
        self.owes_ready = true;
    }

    /// Lines up and says that it is ready. The answer of the server shows where the group is.
    pub fn ask(&mut self, now: Now) {
        self.target = ticks(self.expected(now));
        self.order = None;
        self.owes_ready = true;
        self.was_ready = false;
        self.begin(now, Stage::Seek);
    }

    pub fn order(&mut self, now: Now, order: Order) {
        let repeated = self.order.as_ref().is_some_and(|last| last.repeats(&order));
        match order.kind {
            OrderKind::Play => {
                self.owes_ready = false;
                self.line_up = None;
                self.refused = 0;
                self.was_ready = false;
                self.excused = matches!(self.status, FilmStatus::Loading | FilmStatus::Buffering);
                let running = repeated && self.order_done && self.status != FilmStatus::Paused;
                if !repeated {
                    self.repairs = 0;
                }
                self.order = Some(order);
                if !running {
                    self.order_done = false;
                    self.wait_for_start(now);
                }
            }
            OrderKind::Pause => {
                let moved = (order.position - self.target).abs() > ms(100);
                self.target = order.position;
                self.repairs = 0;
                // Until the film is ready it is paused in the end anyway.
                let under_way = self.owes_ready && self.line_up.is_some();
                if under_way && moved {
                    self.begin(now, Stage::Seek);
                }
                self.order = Some(order);
                self.order_done = under_way;
            }
            OrderKind::Seek => {
                let under_way = repeated && self.owes_ready && self.line_up.is_some();
                if under_way {
                    return;
                }
                if self.was_ready {
                    // The same order again means that the server did not like the position.
                    let same = self.last_seek == Some(order.when);
                    self.refused = if same { self.refused + 1 } else { 1 };
                }
                self.last_seek = Some(order.when);
                self.target = order.position;
                self.order = Some(order);
                self.order_done = true;
                self.owes_ready = true;
                self.was_ready = false;
                if matches!(self.status, FilmStatus::Ended | FilmStatus::Failed) && self.follows {
                    self.said.push(Said::Reopen);
                } else if self.status != FilmStatus::Loading {
                    self.begin(now, Stage::Seek);
                }
            }
            OrderKind::Stop => {}
        }
        self.tick(now);
    }

    /// Between "start at this time" and that time the film waits at the right position.
    fn wait_for_start(&mut self, now: Now) {
        let Some((film, order)) = self.usable().zip(self.order.as_ref()) else {
            return;
        };
        let (left, position) = (order.when - now.server, seconds(order.position));
        if left < ms(250) {
            return;
        }
        self.acted_at = now.local;
        self.set_rate(1.0);
        if self.status != FilmStatus::Paused {
            film.pause();
        }
        if film
            .position()
            .is_none_or(|at| (at - position).abs() > EXACT)
        {
            film.seek(position);
        }
    }

    // --- Time ---

    /// When to call [`Self::tick`] next.
    pub fn wake(&self, now: Now) -> Option<Wake> {
        self.usable()?;
        let pause = if self.line_up.is_some() {
            ms(30)
        } else {
            ms(100)
        };
        let order = self.order.as_ref().filter(|_| !self.order_done);
        let due = order.map(|order| now.local + (order.when - now.server).max(0));
        let regular = now.local + pause;
        Some(Wake {
            at: due.map_or(regular, |due| due.min(regular)),
            exact: due.is_some_and(|due| due <= regular),
        })
    }

    pub fn tick(&mut self, now: Now) {
        self.run_order(now);
        self.go_on(now);
        self.watch(now);
        self.keep_in_step(now);
    }

    /// The film, if it is that of the group and can be moved.
    fn usable(&self) -> Option<Arc<dyn Film>> {
        let loaded = matches!(
            self.status,
            FilmStatus::Playing | FilmStatus::Paused | FilmStatus::Buffering
        );
        self.film.clone().filter(|_| loaded && self.follows)
    }

    fn run_order(&mut self, now: Now) {
        let Some(film) = self.usable() else {
            return;
        };
        if self.line_up.is_none() && self.owes_ready {
            self.target = ticks(self.expected(now));
            self.order = None;
            self.begin(now, Stage::Seek);
        }
        let Some(order) = self.order.as_ref().filter(|_| !self.order_done) else {
            return;
        };
        let left = order.when - now.server;
        if left > 0 && left < LATEST {
            return;
        }
        match order.kind {
            OrderKind::Play => self.start(now),
            OrderKind::Pause => {
                self.order_done = true;
                self.acted_at = now.local;
                self.set_rate(1.0);
                film.pause();
                self.begin(now, Stage::Hold { corrected: false });
            }
            OrderKind::Seek | OrderKind::Stop => self.order_done = true,
        }
    }

    fn start(&mut self, now: Now) {
        let Some(film) = self.usable() else {
            return;
        };
        self.order_done = true;
        self.line_up = None;
        self.acted_at = now.local;
        self.set_rate(1.0);
        self.drift.reset();
        let expected = self.expected(now);
        let far = film
            .position()
            .is_none_or(|at| (expected - at).abs() > START_JUMP);
        if far {
            film.seek(expected + self.lead);
        }
        self.jumped = far;
        film.play();
    }

    fn begin(&mut self, now: Now, stage: Stage) {
        self.set_rate(1.0);
        self.drift.reset();
        self.line_up = Some(LineUp {
            stage,
            at: now.local,
            tries: 0,
        });
    }

    fn go_on(&mut self, now: Now) {
        let Some((film, mut line_up)) = self.usable().zip(self.line_up.take()) else {
            return;
        };
        let target = seconds(self.target);
        let waited = now.local - line_up.at;
        let position = film.position().filter(|at| at.is_finite());
        let off = position.map_or(f64::INFINITY, |at| (at - target).abs());
        let next = match line_up.stage {
            Stage::Recover if self.status == FilmStatus::Buffering => None,
            Stage::Recover | Stage::Seek => {
                if off > EXACT {
                    film.seek(target);
                }
                if self.status == FilmStatus::Paused {
                    film.play();
                }
                Some(Stage::Play)
            }
            Stage::Play => match self.status {
                FilmStatus::Buffering => {
                    line_up.at = now.local;
                    None
                }
                FilmStatus::Playing if waited >= ms(150) => {
                    let near = off < NEAR + seconds(waited);
                    if near || line_up.tries >= TRIES {
                        film.pause();
                        Some(Stage::Hold { corrected: false })
                    } else if waited > ms(2000) {
                        line_up.tries += 1;
                        Some(Stage::Seek)
                    } else {
                        None
                    }
                }
                // Pausing was the last word so far, or the app was not ready for it.
                FilmStatus::Paused if waited > ms(700) => {
                    line_up.tries += 1;
                    if line_up.tries > TRIES {
                        Some(Stage::Hold { corrected: false })
                    } else {
                        film.play();
                        line_up.at = now.local;
                        None
                    }
                }
                _ => None,
            },
            Stage::Hold { .. } if self.status == FilmStatus::Playing && waited < ms(500) => None,
            Stage::Hold { corrected: false } if waited >= ms(60) && off > EXACT => {
                film.seek(target);
                Some(Stage::Hold { corrected: true })
            }
            Stage::Hold { corrected } => {
                let enough = if corrected { ms(150) } else { ms(60) };
                if waited >= enough && (off <= NEAR || waited > ms(1000)) {
                    self.acted_at = now.local;
                    self.lined_up(position);
                    return;
                }
                None
            }
        };
        if let Some(stage) = next {
            line_up.stage = stage;
            line_up.at = now.local;
            self.acted_at = now.local;
        }
        self.line_up = Some(line_up);
    }

    fn lined_up(&mut self, position: Option<f64>) {
        if !std::mem::take(&mut self.owes_ready) {
            return;
        }
        self.was_ready = true;
        self.said.push(match self.refused {
            0 | 1 => Said::Ready(position.map_or(self.target, ticks)),
            // This film cannot be put there any better. What is left is caught up later.
            2 | 3 => Said::Ready(self.target),
            _ => Said::Hopeless,
        });
    }

    /// Notices a film that waits for data, and one that is not in the state it should be in.
    fn watch(&mut self, now: Now) {
        let waits_for_order = self.order.is_some() && !self.order_done;
        if self.film.is_none() || !self.is_settled() {
            return;
        }
        let in_status = now.local - self.status_at;
        let since_action = now.local - self.acted_at;
        let odd = in_status.min(since_action);
        match self.status {
            FilmStatus::Loading | FilmStatus::Buffering => {
                let stalls = in_status > STALL && since_action > STALL_AFTER_ACTION;
                if self.excused || !self.online || !stalls {
                    return;
                }
                let position = self.position().map_or(self.target, ticks);
                self.target = ticks(self.expected(now));
                self.order = None;
                self.owes_ready = true;
                self.was_ready = false;
                self.refused = 0;
                self.begin(now, Stage::Recover);
                self.said.push(Said::Buffering(position));
            }
            FilmStatus::Paused if self.runs() && odd > ms(1000) && self.repairs < TRIES => {
                self.repairs += 1;
                self.start(now);
            }
            FilmStatus::Playing
                if !self.wants_play()
                    && !waits_for_order
                    && odd > ms(400)
                    && self.repairs < TRIES =>
            {
                self.repairs += 1;
                self.pause(now);
                self.begin(now, Stage::Hold { corrected: false });
            }
            _ => {}
        }
    }

    fn keep_in_step(&mut self, now: Now) {
        let steady = self.status == FilmStatus::Playing
            && self.runs()
            && self.line_up.is_none()
            && now.local - self.acted_at > SETTLE
            && now.local - self.status_at > SETTLE / 3;
        if !steady {
            return;
        }
        let Some(film) = self.usable().filter(|_| now.local >= self.sample_at) else {
            return;
        };
        self.sample_at = now.local + SAMPLE_EVERY;
        let Some(position) = film.position() else {
            return;
        };
        let step = self
            .drift
            .add(seconds(now.local), self.expected(now) - position);
        if let Some(late) = self.drift.middle().filter(|_| self.jumped) {
            self.jumped = false;
            self.lead = (self.lead + late * 0.7).clamp(0.0, 1.5);
        }
        match step {
            Some(Step::Rate(rate)) => self.set_rate(rate),
            Some(Step::Jump) => {
                self.set_rate(1.0);
                self.acted_at = now.local;
                self.jumped = true;
                film.seek(self.expected(now) + self.lead);
            }
            None => {}
        }
    }

    fn set_rate(&mut self, rate: f64) {
        if let Some(film) = self.film.as_ref().filter(|_| rate != self.rate) {
            film.set_rate(rate);
        }
        self.rate = rate;
    }
}
