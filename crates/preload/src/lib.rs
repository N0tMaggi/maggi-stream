//! Keeps the next episodes of a series on this computer, so that they play without the
//! network. Always the original file. The film on screen comes first: loading pauses while
//! its buffer is short.

mod disk;
mod index;
mod plan;
mod worker;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Instant;

use maggi_jellyfin::Client;
use maggi_mpv::{PlayerState, Status as Playing};
use serde::Serialize;

use crate::index::Entry;

/// Seconds of buffer below which the film on screen gets the connection for itself, and from
/// which on loading goes on.
const SHORT: f64 = 10.0;
const ENOUGH: f64 = 20.0;
/// The same for a film whose full buffer is shorter than that, as a part of it.
const SHORT_PART: f64 = 0.6;

/// What mpv says about a file that is broken.
const BROKEN: [&str; 3] = [
    "loading failed",
    "unrecognized file format",
    "no audio or video data played",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Problem {
    /// The limit is reached, or the disk is almost full.
    Space,
    /// Tries again by itself.
    Connection,
    Disk,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Film {
    pub item_id: String,
    pub season_id: String,
    pub title: String,
    pub percent: u8,
    pub done: bool,
    /// Belongs to a season somebody asked for.
    pub keep: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// What everything takes up on the disk.
    pub bytes: u64,
    /// Episodes of the server in use.
    pub films: Vec<Film>,
    /// Seasons that have been asked for, but whose episodes are not known yet.
    pub seasons: Vec<String>,
    pub problem: Option<Problem>,
}

/// Works on a thread of its own, which ends with this.
pub struct Preloader(Arc<Shared>);

struct Shared {
    folder: PathBuf,
    free_space: fn(&Path) -> Option<u64>,
    state: Mutex<State>,
    wake: Condvar,
}

#[derive(Default)]
struct State {
    entries: Vec<Entry>,
    client: Option<Client>,
    /// Bytes on the disk. Nothing is loaded before it is known.
    limit: Option<u64>,
    /// How many of the next episodes to load.
    count: usize,
    jobs: VecDeque<Job>,
    /// The title on screen, it is never removed.
    current: Option<String>,
    /// The next episodes, in the order they are needed.
    wanted: Vec<String>,
    /// The film on screen comes from here, not from the server.
    local: bool,
    /// The film on screen needs the connection for itself.
    busy: bool,
    /// Seconds in the buffer of the film on screen when it was full.
    full_buffer: Option<f64>,
    problem: Option<Problem>,
    failures: u32,
    retry_at: Option<Instant>,
    closing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    /// Removes what has been watched.
    Tidy,
    Next {
        item: String,
    },
    Season {
        series: String,
        season: String,
    },
}

impl Preloader {
    /// Goes on with seasons that were not finished as soon as there is a client.
    pub fn open(folder: PathBuf) -> Self {
        Self::with_disk(folder, disk::free_space)
    }

    fn with_disk(folder: PathBuf, free_space: fn(&Path) -> Option<u64>) -> Self {
        let entries = index::load(&folder);
        let shared = Arc::new(Shared {
            folder,
            free_space,
            state: Mutex::new(State {
                entries,
                ..State::default()
            }),
            wake: Condvar::new(),
        });
        shared.sweep(&shared.lock());
        let worker = Arc::clone(&shared);
        // Without the thread nothing is loaded, everything else goes on.
        let _ = thread::Builder::new()
            .name("preload".into())
            .stack_size(512 * 1024)
            .spawn(move || worker.run());
        Self(shared)
    }

    /// `None` when nobody is signed in. Nothing is loaded then.
    pub fn set_client(&self, client: Option<Client>) {
        let client = client.filter(|client| client.session().is_some());
        let same = |a: &Client, b: &Client| a.server() == b.server() && a.session() == b.session();
        self.0.change(|state| {
            match (&state.client, &client) {
                (None, None) => return,
                (Some(old), Some(new)) if same(old, new) => return,
                _ => {}
            }
            state.client = client;
            state.wanted.clear();
            state.jobs = VecDeque::from([Job::Tidy]);
            state.try_again();
        });
    }

    /// How many bytes may be kept, and how many of the next episodes to load.
    pub fn configure(&self, limit: u64, count: usize) {
        self.0.change(|state| {
            if state.limit != Some(limit) {
                state.limit = Some(limit);
                state.try_again();
            }
            if state.count == count {
                return;
            }
            state.count = count;
            if count == 0 {
                state.wanted.clear();
                self.0.remove(state, |entry| !entry.done && !entry.keep);
            }
            if let Some(item) = state.current.clone() {
                state.load_after(item);
            }
        });
    }

    /// This title is on screen, from the server unless [`Self::play`] follows. Loads the
    /// next episodes and removes what has been watched.
    pub fn watching(&self, item: &str) {
        self.0.change(|state| {
            state.local = false;
            state.busy = true;
            state.full_buffer = None;
            if state.current.as_deref() != Some(item) {
                state.current = Some(item.to_owned());
                state.load_after(item.to_owned());
            }
        });
    }

    /// The film on screen comes from here if this returns its file. `listed` is the size in
    /// the library of the server.
    pub fn play(&self, item: &str, version: &str, listed: Option<u64>) -> Option<PathBuf> {
        let mut state = self.0.lock();
        let server = state.client.as_ref()?.server().to_owned();
        let entry = state
            .entries
            .iter_mut()
            .find(|entry| entry.done && entry.is(&server, item, version))?;
        let path = self.0.folder.join(entry.file());
        if !path.is_file() || entry.listed != listed {
            // Somebody has cleaned up by hand, or the server has another file by now.
            let id = entry.id;
            state.entries.retain(|entry| entry.id != id);
            self.0.save(&mut state);
            return None;
        }
        entry.opened = true;
        state.local = true;
        state.busy = false;
        self.0.save(&mut state);
        drop(state);
        self.0.wake.notify_all();
        Some(path)
    }

    /// The file of the film on screen, if that is what is being played.
    pub fn on_screen(&self, item: &str, version: &str) -> Option<PathBuf> {
        let state = self.0.lock();
        let server = state.client.as_ref().filter(|_| state.local)?.server();
        let is_open = |entry: &&Entry| entry.done && entry.is(server, item, version);
        let entry = state.entries.iter().find(is_open)?;
        (state.current.as_deref() == Some(item)).then(|| self.0.folder.join(entry.file()))
    }

    /// Nothing is on screen any more.
    pub fn stopped(&self) {
        self.0.change(|state| {
            state.current = None;
            state.local = false;
            state.busy = false;
            state.jobs.push_back(Job::Tidy);
        });
    }

    /// Follows the film on screen. Cheap enough for every new position.
    pub fn observe(&self, player: &PlayerState) {
        let mut state = self.0.lock();
        if state.local {
            let broken = player.status == Playing::Error
                && BROKEN.contains(&player.error.as_deref().unwrap_or_default());
            if broken {
                // The next attempt has to use the server.
                state.local = false;
                let item = state.current.clone();
                state.entries.retain(|e| Some(&e.item_id) != item.as_ref());
                self.0.save(&mut state);
            }
            return;
        }
        let busy = state.current.is_some() && state.needs_connection(player);
        if std::mem::replace(&mut state.busy, busy) != busy {
            drop(state);
            self.0.wake.notify_all();
        }
    }

    /// Loads a season, without the episodes that have been watched.
    pub fn load_season(&self, series: &str, season: &str) {
        self.0.change(|state| {
            let job = Job::Season {
                series: series.to_owned(),
                season: season.to_owned(),
            };
            if !state.jobs.contains(&job) {
                state.jobs.push_back(job);
            }
            state.try_again();
        });
    }

    pub fn remove_season(&self, season: &str) {
        self.0.change(|state| {
            state
                .jobs
                .retain(|job| !matches!(job, Job::Season { season: s, .. } if s == season));
            self.0.remove(state, |entry| entry.season_id == season);
            state.try_again();
        });
    }

    /// Removes everything except the film on screen.
    pub fn clear(&self) {
        self.0.change(|state| {
            state.jobs.clear();
            state.wanted.clear();
            self.0.remove(state, |_| true);
            state.try_again();
        });
    }

    pub fn status(&self) -> Status {
        let state = self.0.lock();
        let server = state.client.as_ref().map(Client::server);
        let shown = |entry: &&Entry| {
            server == Some(&entry.server)
                && (entry.done || entry.keep || state.wanted.contains(&entry.item_id))
        };
        Status {
            bytes: state.entries.iter().map(|entry| entry.stored).sum(),
            films: state
                .entries
                .iter()
                .filter(shown)
                .map(Entry::film)
                .collect(),
            seasons: state
                .jobs
                .iter()
                .filter_map(|job| match job {
                    Job::Season { season, .. } => Some(season.clone()),
                    _ => None,
                })
                .collect(),
            problem: state.problem,
        }
    }
}

impl Drop for Preloader {
    fn drop(&mut self) {
        self.0.change(|state| state.closing = true);
    }
}

impl State {
    fn try_again(&mut self) {
        self.problem = None;
        self.failures = 0;
        self.retry_at = None;
    }

    /// Plans what comes after `item`, before everything else.
    fn load_after(&mut self, item: String) {
        self.jobs.retain(|job| matches!(job, Job::Season { .. }));
        self.jobs.push_front(Job::Next { item });
        self.try_again();
    }

    fn needs_connection(&mut self, player: &PlayerState) -> bool {
        let ahead = player.buffered_seconds - player.position_seconds;
        let ends = player.duration_seconds > 0.0
            && player.buffered_seconds >= player.duration_seconds - 1.0;
        match player.status {
            Playing::Loading | Playing::Buffering => true,
            Playing::Idle | Playing::Error | Playing::Ended => false,
            Playing::Playing | Playing::Paused if player.buffer_full => {
                self.full_buffer = Some(ahead);
                false
            }
            Playing::Playing | Playing::Paused => {
                let full = self.full_buffer.unwrap_or(f64::INFINITY);
                if ends || ahead >= ENOUGH {
                    false
                } else if ahead < SHORT.min(full * SHORT_PART) {
                    true
                } else {
                    self.busy
                }
            }
        }
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.lock());
        self.wake.notify_all();
    }

    /// Leaves the film on screen alone.
    fn remove(&self, state: &mut State, which: impl Fn(&Entry) -> bool) {
        let current = state.current.clone();
        state
            .entries
            .retain(|entry| Some(&entry.item_id) == current.as_ref() || !which(entry));
        self.save(state);
    }
}

#[cfg(test)]
mod tests;
