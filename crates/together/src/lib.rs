//! Watches a film in step with others, in the SyncPlay groups of a Jellyfin server.
//!
//! The server decides what the group does and when. [`Together`] keeps the connection,
//! compares the clocks, and moves the [`Film`] of the app at the right moment. What somebody
//! does in the app goes to the group as a [`Request`] and comes back as an order for all.

mod clock;
mod drift;
mod engine;
mod episodes;
mod events;
mod group;
mod message;
mod player;
#[cfg(test)]
mod testing;

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use maggi_jellyfin::{Client, Error};
use serde::{Deserialize, Serialize};

use engine::{Bell, Mail, Session};
use events::{Events, lock};
use group::{Goal, Input};

const ENTER_TIMEOUT: Duration = Duration::from_secs(20);
const SIGN_OUT_TIMEOUT: Duration = Duration::from_secs(2);
const LEAVE_TIMEOUT: Duration = Duration::from_secs(10);

/// A group on the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// Names of the users. Somebody with two devices is in it once.
    pub participants: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupState {
    /// Nothing has been chosen yet.
    #[default]
    Idle,
    /// Somebody is still loading. [`Request::Play`] starts without them.
    Waiting,
    Paused,
    Playing,
}

/// Everything an app shows about the group.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// `None` outside of a group. Everything else has its default then.
    pub group: Option<Group>,
    pub state: GroupState,
    /// False after the connection was lost, until it is back.
    pub connected: bool,
    /// False while this app is in the group without playing its film. The others do not wait.
    pub following: bool,
    /// The title of the group.
    pub item_id: Option<String>,
    pub has_next: bool,
    pub has_previous: bool,
}

/// Why something did not work. The apps have a text for every one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Problem {
    /// The user may not create or join groups.
    NotAllowed,
    GroupGone,
    /// Somebody in the group may not see the title, or this user may not see that of the group.
    NoLibraryAccess,
    Connection,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    Status {
        status: Status,
    },
    /// Open this title in the player and [`Together::attach`] it. Also comes for the title
    /// that is open already when it has to be loaded again.
    Open {
        item_id: String,
        start_seconds: f64,
    },
    /// The group has stopped the film.
    Stop,
    Joined {
        name: String,
    },
    Left {
        name: String,
    },
    Problem {
        problem: Problem,
    },
}

/// What somebody wants for the whole group.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Request {
    /// A new title for everybody, with the episodes after it.
    Open {
        item_id: String,
        start_seconds: f64,
    },
    Play,
    Pause,
    Seek {
        seconds: f64,
    },
    Next,
    Previous,
    /// Plays the title of the group again after [`Together::detach`].
    Follow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilmStatus {
    Loading,
    Playing,
    Paused,
    /// Waits for data.
    Buffering,
    Ended,
    Failed,
}

/// The player of the app. Called from a thread of [`Together`], must not call back into it.
pub trait Film: Send + Sync {
    /// Seconds from the start, as exact as possible. `None` while nothing is loaded.
    fn position(&self) -> Option<f64>;
    fn play(&self);
    fn pause(&self);
    fn seek(&self, seconds: f64);
    /// 1 is the normal speed. Small differences catch up with the others.
    fn set_rate(&self, rate: f64);
}

/// One per app. Clones are the same. No thread and no connection outside of a group.
#[derive(Clone)]
pub struct Together {
    handle: Arc<Handle>,
}

/// Leaves the group when the last clone is gone.
struct Handle {
    shared: Arc<Shared>,
    /// Held while one thread creates or joins a group, which can take seconds. Everything
    /// that must not block stays away from it.
    entering: Mutex<()>,
}

/// What the app and the threads of a group share.
struct Shared {
    events: Events,
    state: Mutex<State>,
}

/// Only ever locked for a moment, never around a call into the app or to the server.
#[derive(Default)]
struct State {
    client: Option<Client>,
    film: Option<Attached>,
    session: Option<Session>,
    sessions: u64,
    /// How often the app wanted to leave. Creating or joining a group looks at it after
    /// everything it has waited for.
    leaves: u64,
    status: Status,
    /// Of the last session, which may still be telling the server that it leaves.
    leaving: Option<Arc<Bell>>,
}

#[derive(Clone)]
struct Attached {
    item: String,
    film: Arc<dyn Film>,
    status: FilmStatus,
}

impl Together {
    /// `on_event` runs on a thread of its own and may call back.
    pub fn new(on_event: impl Fn(Event) + Send + Sync + 'static) -> Self {
        Self {
            handle: Arc::new(Handle {
                shared: Arc::new(Shared {
                    events: Events::new(on_event),
                    state: Mutex::default(),
                }),
                entering: Mutex::default(),
            }),
        }
    }

    /// The signed-in user, `None` after signing out. A change leaves the group and waits a
    /// moment for it, so that the server knows it before the sign-in ends. The same user
    /// again is no change.
    pub fn set_client(&self, client: Option<Client>) {
        let client = client.filter(|client| client.session().is_some());
        let who = |client: &Client| {
            let session = client
                .session()
                .map(|s| (s.token.clone(), s.user.id.clone()));
            (client.server().to_owned(), session)
        };
        let leaving = {
            let mut state = self.state();
            let same = state.client.as_ref().map(who) == client.as_ref().map(who);
            state.client = client;
            if same {
                return;
            }
            // The session keeps its own client for leaving.
            state.leaves += 1;
            self.handle.shared.leave(&mut state);
            state.leaving.clone()
        };
        if let Some(leaving) = leaving {
            leaving.wait(SIGN_OUT_TIMEOUT);
        }
    }

    /// Asks the server, so it blocks. Like [`Self::create`] and [`Self::join`].
    pub fn groups(&self) -> Result<Vec<Group>, Problem> {
        let groups = self.client()?.sync_play_groups();
        let groups = groups.map_err(|error| Problem::of(&error))?;
        Ok(groups
            .into_iter()
            .map(|group| Group {
                id: message::normal_id(&group.id),
                name: group.name,
                participants: group.participants,
            })
            .collect())
    }

    /// Creates a group and joins it. Returns once this app is in it.
    pub fn create(&self, name: &str) -> Result<(), Problem> {
        self.enter(Goal::Create(name.to_owned()))
    }

    pub fn join(&self, group_id: &str) -> Result<(), Problem> {
        self.enter(Goal::Join(group_id.to_owned()))
    }

    /// The film goes on alone. Never blocks.
    pub fn leave(&self) {
        let mut state = self.state();
        state.leaves += 1;
        self.handle.shared.leave(&mut state);
    }

    /// For the end of the app: leaves and waits until the server knows it, but not longer than
    /// this. Also finishes a [`Self::leave`] or [`Self::set_client`] from just before. Returns
    /// at once outside of a group.
    pub fn close(&self, patience: Duration) {
        self.leave();
        let leaving = self.state().leaving.clone();
        if let Some(leaving) = leaving {
            leaving.wait(patience);
        }
    }

    pub fn status(&self) -> Status {
        lock(&self.handle.shared.state).status.clone()
    }

    /// Never blocks. Does nothing outside of a group. Failures come as [`Event::Problem`].
    pub fn request(&self, request: Request) {
        self.tell(&mut self.state(), Input::Request(request));
    }

    /// The player has started to load this title. Call it for every film, also outside of a
    /// group: one that is joined or created later starts from it. Replaces the one before.
    /// In a group, a title that is not the one of the group becomes the new one for everybody.
    pub fn attach(&self, item_id: &str, film: Arc<dyn Film>) {
        let item = item_id.to_owned();
        let mut state = self.state();
        state.film = Some(Attached {
            item: item.clone(),
            film: Arc::clone(&film),
            status: FilmStatus::Loading,
        });
        self.tell(&mut state, Input::Attach { item, film });
    }

    /// Every change of the player. Never blocks.
    pub fn film_changed(&self, status: FilmStatus) {
        let mut state = self.state();
        if let Some(film) = &mut state.film {
            film.status = status;
        }
        self.tell(&mut state, Input::Film(status));
    }

    /// The player was closed. The app stays in the group, the others do not wait for it.
    pub fn detach(&self) {
        let mut state = self.state();
        state.film = None;
        self.tell(&mut state, Input::Detach);
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.handle.shared.state)
    }

    /// With the lock held, so that a new session misses nothing and gets nothing twice.
    fn tell(&self, state: &mut State, input: Input) {
        if let Some(session) = &state.session {
            let _ = session.mail.send(Mail::Input(input));
        }
    }

    fn client(&self) -> Result<Client, Problem> {
        self.state().client.clone().ok_or(Problem::NotAllowed)
    }

    fn enter(&self, goal: Goal) -> Result<(), Problem> {
        let _one_at_a_time = lock(&self.handle.entering);
        self.client()?;
        let (leaves, leaving) = {
            let mut state = self.state();
            self.handle.shared.leave(&mut state);
            (state.leaves, state.leaving.clone())
        };
        // The server could mix up leaving the old group and being in the new one.
        if let Some(leaving) = leaving {
            leaving.wait(LEAVE_TIMEOUT);
        }
        let shared = &self.handle.shared;
        let (id, answer) = {
            let mut state = lock(&shared.state);
            if state.leaves != leaves {
                return Err(Problem::Connection);
            }
            let client = state.client.clone().ok_or(Problem::NotAllowed)?;
            state.sessions += 1;
            let id = state.sessions;
            let film = state.film.clone();
            let (session, answer) = engine::start(id, client, goal, Arc::clone(shared), film)
                .map_err(|_| Problem::Unknown)?;
            state.session = Some(session);
            (id, answer)
        };
        match answer.recv_timeout(ENTER_TIMEOUT) {
            Ok(result) => result,
            Err(_) => {
                // Too slow, or the app has left in the meantime.
                let mut state = lock(&shared.state);
                if state.session.as_ref().is_some_and(|s| s.id == id) {
                    shared.leave(&mut state);
                }
                Err(Problem::Connection)
            }
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let session = lock(&self.shared.state).session.take();
        if let Some(session) = session {
            let _ = session.mail.send(Mail::Leave);
        }
    }
}

impl Shared {
    fn leave(&self, state: &mut State) {
        let Some(session) = state.session.take() else {
            return;
        };
        let _ = session.mail.send(Mail::Leave);
        state.leaving = Some(session.gone);
        self.events.forget();
        self.end(state, None);
    }

    fn end(&self, state: &mut State, problem: Option<Problem>) {
        if let Some(problem) = problem {
            self.events.send(Event::Problem { problem });
        }
        if state.status != Status::default() {
            state.status = Status::default();
            self.events.send(Event::Status {
                status: Status::default(),
            });
        }
    }

    // --- Called by a session, which the app may have left already ---

    fn current(&self, id: u64) -> Option<MutexGuard<'_, State>> {
        let state = lock(&self.state);
        let current = state.session.as_ref().is_some_and(|s| s.id == id);
        current.then_some(state)
    }

    fn publish(&self, id: u64, status: &Status) {
        let Some(mut state) = self.current(id) else {
            return;
        };
        if state.status != *status {
            state.status = status.clone();
            self.events.send(Event::Status {
                status: status.clone(),
            });
        }
    }

    fn event(&self, id: u64, event: Event) {
        if let Some(_state) = self.current(id) {
            self.events.send(event);
        }
    }

    fn over(&self, id: u64, problem: Option<Problem>) {
        if let Some(mut state) = self.current(id) {
            state.leaving = state.session.take().map(|session| session.gone);
            self.end(&mut state, problem);
        }
    }
}

impl Problem {
    fn of(error: &Error) -> Self {
        match error {
            Error::Unauthorized | Error::Forbidden => Self::NotAllowed,
            Error::NotFound => Self::GroupGone,
            Error::Unreachable(_) | Error::Redirected(_) | Error::RateLimited => Self::Connection,
            Error::Unexpected(_) | Error::CredentialStore(_) => Self::Unknown,
        }
    }
}
