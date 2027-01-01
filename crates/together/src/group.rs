//! What this app knows about its group and does in it. Takes everything that happens as an
//! [`Input`] and answers with [`Output`]s, without threads and network of its own.

use std::collections::VecDeque;
use std::sync::Arc;

use maggi_jellyfin::time::TICKS_PER_SECOND;
use maggi_jellyfin::{Error, SyncPlayCall, SyncPlayGroup, SyncPlayMoment, group_name};

use crate::clock::{Clock, Sample};
use crate::message::{self, Message, Order, OrderKind, Queue, Title, Update, seconds, ticks};
use crate::player::{Now, Player, Said, Wake};
use crate::{Event, Film, FilmStatus, Group, GroupState, Problem, Request, Status};

/// How long the app may take to open a title before the others stop waiting for it.
const OPEN_TIMEOUT: i64 = 20 * TICKS_PER_SECOND;
/// The app has left out titles that were replaced before it came to them.
const SKIPPED: i64 = 3 * TICKS_PER_SECOND / 2;
/// The server says nothing when somebody may not see a new title.
const QUEUE_TIMEOUT: i64 = 6 * TICKS_PER_SECOND;
const JOIN_TIMEOUT: i64 = 10 * TICKS_PER_SECOND;
const JOIN_AGAIN: i64 = 3 * TICKS_PER_SECOND;
/// Who is told that the group waits gets an order at once. If not, the server has forgotten
/// that this film is ready.
const NO_ORDER: i64 = TICKS_PER_SECOND;
/// All apps reach the end of an episode together, and one of them is enough. Up to this long
/// they wait for another one to be first.
const NEXT_SPREAD: i64 = TICKS_PER_SECOND / 4;
/// A request for the next title that comes too late makes the server wait for nobody, without
/// telling anybody. The first app that notices puts the group right.
const STUCK: i64 = TICKS_PER_SECOND;
const STUCK_SPREAD: i64 = 2 * TICKS_PER_SECOND;
const LOOK_WHILE_PLAYING: i64 = 20 * TICKS_PER_SECOND;
/// The reason for a pause follows the order at once.
const EXPLAINED: i64 = TICKS_PER_SECOND / 5;
/// Between two attempts to tell the server whether it has to wait for this app.
const IGNORE_AGAIN: i64 = 3 * TICKS_PER_SECOND;
/// Some apps close the old film before they open the next one.
const SWITCHING: i64 = 5 * TICKS_PER_SECOND;
/// Play so shortly after a jump belongs to it, and is not a wish to start without the others.
const WITH_SEEK: i64 = TICKS_PER_SECOND;
const READY_TRIES: u8 = 5;
const LOOK_EVERY: i64 = 2 * TICKS_PER_SECOND;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Goal {
    Create(String),
    Join(String),
}

pub enum Input {
    Connected,
    Disconnected(Error),
    Message(Message),
    Clock(Sample),
    Request(Request),
    Attach { item: String, film: Arc<dyn Film> },
    Film(FilmStatus),
    Detach,
    Done(Job, Result<(), Error>),
    Groups(Vec<SyncPlayGroup>),
}

/// Something for the network, done one after the other.
#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    /// `asked` if somebody waits for it and wants to know when it fails.
    Call { call: SyncPlayCall, asked: bool },
    /// Looks for the episodes after the title and makes a queue of them. `alone` without them,
    /// and in the result if there are none.
    Open {
        item: String,
        start: i64,
        alone: bool,
    },
    /// Asks for the list of groups.
    Look,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    Job(Job),
    Event(Event),
    /// Creating or joining is done.
    Entered,
    /// The group is over for this app. Nothing follows.
    Over(Problem),
}

/// A title this app has asked the group to play.
struct Wanted {
    item: String,
    /// When the server got it. `None` while it is on the way.
    sent: Option<i64>,
    start: i64,
    /// Without the episodes after it.
    alone: bool,
    /// The film was paused to begin together.
    paused: bool,
    /// It was paused before, and the group shall begin paused as well.
    stay_paused: bool,
    /// The player was closed again in the meantime.
    given_up: bool,
}

pub struct Membership {
    goal: Goal,
    /// Name of the signed-in user.
    user: String,
    /// This app made the group, and makes it again if it is gone after a lost connection.
    creator: bool,
    /// The group is gone. Another device of this user may have made it again.
    searching: bool,
    /// The web socket is open.
    connected: bool,
    /// The server counts this app to the group and sends messages.
    joined: bool,
    join_sent: Option<i64>,
    /// The server may know this app in a group.
    was_sent: bool,
    join_at: Option<i64>,
    group: Option<Group>,
    state: GroupState,
    /// Raised with every change of the state.
    state_changes: u64,
    /// The group will play as soon as everybody is ready.
    wants_play: bool,
    waiting_since: i64,
    looked: Option<(i64, u64)>,
    title: Option<Title>,
    queue_updated: i64,
    /// When the last order was given. Messages are sent side by side and may overtake each
    /// other.
    ordered: i64,
    /// An order that overtook the title it belongs to.
    early: Option<Order>,
    /// The group was stopped and can go on with its title.
    stopped: bool,
    following: bool,
    /// The others shall not wait for this app.
    ignoring: bool,
    /// What the server was told last, `None` if it may not know it.
    ignoring_told: Option<bool>,
    ignoring_at: i64,
    /// The user has closed the player during a title and does not want the next one either,
    /// until somebody chooses a new title.
    away: bool,
    /// The next queue only tells where the group is.
    rejoined: bool,
    /// The title in the player of the app.
    film_item: Option<String>,
    attached_at: i64,
    /// Titles the app was asked to open and has not attached yet.
    opens: VecDeque<String>,
    opened_at: i64,
    /// Titles the app was opening when the player was closed, and when that was.
    dropped: Option<(i64, VecDeque<String>)>,
    /// The user has opened the film of the app by hand. It becomes the title for all as soon
    /// as it has a position.
    chosen: bool,
    /// The film is paused because of that, not by the user.
    held: bool,
    /// When this app has asked a playing group to jump.
    jumped_at: Option<i64>,
    wanted: Option<Wanted>,
    /// When to ask for what follows this entry of the queue.
    next_at: Option<(i64, String)>,
    /// When to put the group right, if nothing happens until then.
    rescue_at: Option<i64>,
    /// The group was paused. If nothing says why until then, it waits for somebody who joined.
    unexplained_at: Option<i64>,
    /// This app has just asked for a pause.
    asked_pause: bool,
    /// How often the server did not get that the film is ready.
    unheard: u8,
    player: Player,
    clock: Clock,
    out: Vec<Output>,
}

impl Membership {
    /// `clock_guess` is the time of the server minus the local one, as far as it is known.
    pub fn new(goal: Goal, user: &str, clock_guess: i64) -> Self {
        Self {
            creator: matches!(goal, Goal::Create(_)),
            goal,
            user: user.to_owned(),
            searching: false,
            connected: false,
            joined: false,
            join_sent: None,
            was_sent: false,
            join_at: None,
            group: None,
            state: GroupState::Idle,
            state_changes: 0,
            wants_play: false,
            waiting_since: 0,
            looked: None,
            title: None,
            queue_updated: 0,
            ordered: 0,
            early: None,
            stopped: false,
            following: false,
            ignoring: false,
            ignoring_told: Some(false),
            ignoring_at: 0,
            away: false,
            rejoined: false,
            film_item: None,
            attached_at: 0,
            opens: VecDeque::new(),
            opened_at: 0,
            dropped: None,
            chosen: false,
            held: false,
            jumped_at: None,
            wanted: None,
            next_at: None,
            rescue_at: None,
            unexplained_at: None,
            asked_pause: false,
            unheard: 0,
            player: Player::new(),
            clock: Clock::new(clock_guess),
            out: Vec::new(),
        }
    }

    pub fn status(&self) -> Status {
        let Some(group) = self.group.clone() else {
            return Status::default();
        };
        let title = self.title.as_ref();
        Status {
            group: Some(group),
            state: self.state,
            connected: self.joined,
            following: self.following,
            item_id: title.map(|title| title.item.clone()),
            has_next: title.is_some_and(|title| title.has_next),
            has_previous: title.is_some_and(|title| title.has_previous),
        }
    }

    pub fn handle(&mut self, local: i64, input: Input) -> Vec<Output> {
        let now = self.now(local);
        match input {
            Input::Connected => {
                self.connected = true;
                self.enter(now);
            }
            Input::Disconnected(error) => self.disconnected(&error),
            Input::Message(message) => self.message(now, message),
            Input::Clock(sample) => {
                self.clock.add(sample);
                if self.joined {
                    self.call(SyncPlayCall::Ping(self.clock.ping()));
                }
            }
            Input::Request(request) => self.request(now, request),
            Input::Attach { item, film } => self.attach(now, &item, film),
            Input::Film(status) => self.film_changed(now, status),
            Input::Detach => self.detach(now),
            Input::Done(job, result) => self.done(now, job, result),
            Input::Groups(groups) => self.compare(now, groups),
        }
        self.tick(local)
    }

    pub fn wake(&self, local: i64) -> Wake {
        let later = Wake {
            at: local + TICKS_PER_SECOND / 2,
            exact: false,
        };
        self.player.wake(self.now(local)).unwrap_or(later)
    }

    pub fn tick(&mut self, local: i64) -> Vec<Output> {
        let now = self.now(local);
        self.player.tick(now);
        self.check_membership(now);
        if self.joined {
            self.tell_ignoring(now);
            self.check_opening(now);
            self.check_choice(now);
            self.check_waiting(now);
            self.check_next(now);
            self.check_stuck(now);
            self.tell_ignoring(now);
        }
        self.listen(now);
        std::mem::take(&mut self.out)
    }

    /// Whether there is something to leave.
    pub fn has_asked_to_join(&self) -> bool {
        self.was_sent
    }

    /// The film goes on alone.
    pub fn release(&mut self) {
        if self.wanted.as_ref().is_some_and(|wanted| wanted.paused) {
            self.player.resume();
        }
        self.player.release(self.wants_play);
    }

    fn now(&self, local: i64) -> Now {
        Now {
            local,
            server: local + self.clock.offset(),
        }
    }

    fn event(&mut self, event: Event) {
        self.out.push(Output::Event(event));
    }

    fn problem(&mut self, problem: Problem) {
        self.event(Event::Problem { problem });
    }

    fn call(&mut self, call: SyncPlayCall) {
        self.out.push(Output::Job(Job::Call { call, asked: false }));
    }

    fn ask(&mut self, call: SyncPlayCall) {
        self.out.push(Output::Job(Job::Call { call, asked: true }));
    }

    /// Until the server has heard it.
    fn tell_ignoring(&mut self, now: Now) {
        if self.ignoring_told != Some(self.ignoring) && now.local >= self.ignoring_at {
            self.ignoring_told = Some(self.ignoring);
            self.call(SyncPlayCall::IgnoreWait(self.ignoring));
        }
    }

    fn set_state(&mut self, now: Now, state: GroupState) {
        if state == GroupState::Waiting && self.state != state {
            self.waiting_since = now.local;
        }
        self.state = state;
        self.state_changes += 1;
        self.rescue_at = None;
        self.unexplained_at = None;
        match state {
            GroupState::Playing => self.wants_play = true,
            GroupState::Paused | GroupState::Idle => self.wants_play = false,
            GroupState::Waiting => {}
        }
    }

    // --- Being in the group ---

    fn enter(&mut self, now: Now) {
        let call = match &self.goal {
            Goal::Create(name) => SyncPlayCall::Create(name.clone()),
            Goal::Join(id) => SyncPlayCall::Join(id.clone()),
        };
        self.join_at = None;
        self.searching = false;
        self.join_sent = Some(now.local);
        self.was_sent = true;
        self.call(call);
    }

    fn disconnected(&mut self, error: &Error) {
        self.connected = false;
        self.player.set_online(false);
        self.joined = false;
        self.join_at = None;
        self.join_sent = None;
        self.searching = false;
        self.take_back();
        // The sign-in is no longer valid, trying again does not help.
        let refused = matches!(error, Error::Unauthorized | Error::Forbidden);
        if self.group.is_none() || refused {
            self.out.push(Output::Over(Problem::of(error)));
        }
    }

    /// The server has dropped this app, for example because it was away for too long.
    fn lost(&mut self, now: Now) {
        if self.joined {
            self.joined = false;
            let last = self.join_sent.take().unwrap_or(i64::MIN / 2);
            self.join_at = Some(now.local.max(last + JOIN_AGAIN));
        }
    }

    /// A title that is on its way to a group this app is no longer in. The film goes on, and is
    /// offered again if the next group has no title.
    fn take_back(&mut self) {
        let Some(wanted) = self.wanted.take() else {
            return;
        };
        if wanted.paused {
            self.player.resume();
        }
        if self.film_item.as_ref() == Some(&wanted.item) {
            self.chosen = !wanted.given_up;
        } else if wanted.sent.is_none() {
            self.problem(Problem::Connection);
        }
    }

    /// A group ends when its last member loses the connection.
    fn gone(&mut self) {
        if self.group.is_none() {
            self.out.push(Output::Over(Problem::GroupGone));
        } else if matches!(self.goal, Goal::Join(_)) {
            self.searching = true;
            self.out.push(Output::Job(Job::Look));
        }
    }

    /// Two devices of one user must not end up in two groups.
    fn search(&mut self, now: Now, groups: &[SyncPlayGroup]) {
        let Some(old) = &self.group else {
            return;
        };
        let same = groups.iter().find(|group| {
            group.name == old.name
                && group.participants.contains(&self.user)
                && message::normal_id(&group.id) != old.id
        });
        match same {
            Some(group) => self.goal = Goal::Join(group.id.clone()),
            None if self.creator => self.goal = Goal::Create(old.name.clone()),
            None => {
                self.out.push(Output::Over(Problem::GroupGone));
                return;
            }
        }
        self.enter(now);
    }

    fn check_membership(&mut self, now: Now) {
        // Without the socket, the answers of the server would be lost.
        if !self.connected {
            return;
        }
        if self.join_at.is_some_and(|at| now.local >= at) {
            self.enter(now);
        }
        let late = |sent: i64| now.local - sent > JOIN_TIMEOUT;
        if !self.joined && self.group.is_some() && self.join_sent.is_some_and(late) {
            self.enter(now);
        }
    }

    fn joined(&mut self, now: Now, id: String, name: String, state: GroupState, who: Vec<String>) {
        let is_goal = match &self.goal {
            // A late answer may still be about a group from before.
            Goal::Create(own) => name == group_name(own),
            Goal::Join(goal) => message::normal_id(goal) == id,
        };
        if !is_goal {
            return;
        }
        let first = self.group.is_none();
        self.take_back();
        let watching = self.film_item.is_some() && (first || self.following || self.chosen);
        let created = matches!(self.goal, Goal::Create(_));
        let other = self
            .group
            .as_ref()
            .is_some_and(|old| created || old.id != id);
        self.goal = Goal::Join(id.clone());
        self.joined = true;
        self.player.set_online(true);
        self.join_at = None;
        self.group = Some(Group {
            id,
            name,
            participants: who,
        });
        self.early = None;
        self.queue_updated = 0;
        // A group without a title takes the film that is open here.
        self.chosen = (created || state == GroupState::Idle) && watching;
        // The film may have been waiting for the others of the group before.
        self.held |= other && self.wants_play;
        self.set_state(now, state);
        self.call(SyncPlayCall::Ping(self.clock.ping()));
        if first {
            self.out.push(Output::Entered);
            return;
        }
        // The server may have forgotten it, or remember what was before.
        self.ignoring_told = None;
        self.ignoring_at = 0;
        self.rejoined = true;
        if other {
            self.title = None;
            self.following = false;
            self.opens.clear();
            self.player.unfollow();
        }
    }

    // --- Messages ---

    fn message(&mut self, now: Now, message: Message) {
        match message {
            Message::KeepAlive { .. } => {}
            Message::Order { group, order } => {
                if self.joined && self.is_group(&group) {
                    self.order(now, order);
                }
            }
            Message::Group { group, update } => match update {
                Update::Joined {
                    name,
                    state,
                    participants,
                } => self.joined(now, group, name, state, participants),
                Update::Gone => self.gone(),
                Update::NoLibraryAccess => self.out.push(Output::Over(Problem::NoLibraryAccess)),
                // Says which group was left, or nothing if there was none.
                Update::NotInGroup if group.is_empty() || self.is_group(&group) => self.lost(now),
                update if self.joined && self.is_group(&group) => self.update(now, update),
                _ => {}
            },
        }
    }

    fn is_group(&self, id: &str) -> bool {
        self.group.as_ref().is_some_and(|group| group.id == id)
    }

    fn update(&mut self, now: Now, update: Update) {
        match update {
            Update::UserJoined(name) => {
                // Every name is there once, also with two devices.
                if let Some(group) = &mut self.group
                    && !group.participants.contains(&name)
                {
                    group.participants.push(name.clone());
                }
                self.event(Event::Joined { name });
                self.look(now);
            }
            Update::UserLeft(name) => {
                self.event(Event::Left { name });
                // Somebody with two devices may still be there, only the server knows.
                self.look(now);
            }
            Update::State { state, reason } => {
                // A playing group pauses at once. This one was not really playing any more.
                let stuck = self.state == GroupState::Playing
                    && state == GroupState::Waiting
                    && reason == "Pause";
                if stuck && self.player.runs() {
                    let wait = if self.asked_pause { 0 } else { STUCK };
                    self.rescue_at = Some(now.local + wait);
                    return;
                }
                self.asked_pause = false;
                self.set_state(now, state);
                match reason.as_str() {
                    "Pause" => self.wants_play = false,
                    "Unpause" => self.wants_play = true,
                    _ => {}
                }
            }
            Update::Queue(queue) => self.queue(now, queue),
            _ => {}
        }
    }

    fn order(&mut self, now: Now, order: Order) {
        if order.kind == OrderKind::Stop {
            if order.emitted >= self.queue_updated && self.title.is_some() {
                self.stop(now);
            }
            return;
        }
        let of_title = |title: &Title| title.playlist_item == order.playlist_item;
        if !self.title.as_ref().is_some_and(of_title) {
            if order.emitted > self.queue_updated && !order.playlist_item.is_empty() {
                self.early = Some(order);
            }
            return;
        }
        if order.emitted < self.ordered {
            return;
        }
        self.ordered = order.emitted;
        self.unheard = 0;
        match order.kind {
            OrderKind::Play => self.set_state(now, GroupState::Playing),
            OrderKind::Seek => self.set_state(now, GroupState::Waiting),
            OrderKind::Pause if self.state == GroupState::Playing => {
                self.unexplained_at = Some(now.local + EXPLAINED);
            }
            OrderKind::Pause | OrderKind::Stop => {}
        }
        self.player.order(now, order);
    }

    fn stop(&mut self, now: Now) {
        self.title = None;
        self.stopped = true;
        self.opens.clear();
        self.set_state(now, GroupState::Idle);
        self.player.unfollow();
        // A film that somebody watches alone is not over.
        if std::mem::take(&mut self.following) {
            self.film_item = None;
            self.event(Event::Stop);
        }
    }

    fn queue(&mut self, now: Now, queue: Queue) {
        if queue.updated < self.queue_updated {
            return;
        }
        self.queue_updated = queue.updated;
        self.next_at = None;
        let Some(title) = queue.title else {
            self.title = None;
            self.following = false;
            self.player.unfollow();
            return;
        };
        let same = self
            .title
            .as_ref()
            .is_some_and(|old| old.playlist_item == title.playlist_item);
        let wanted = self.wanted.take_if(|wanted| wanted.item == title.item);
        self.title = Some(title.clone());
        if same && !queue.restarts {
            return;
        }
        self.ordered = 0;
        self.unheard = 0;
        self.stopped = false;
        self.chosen = false;
        self.wants_play = true;
        let state = if queue.playing {
            GroupState::Playing
        } else {
            GroupState::Waiting
        };
        self.set_state(now, state);

        let given_up = wanted.as_ref().is_some_and(|wanted| wanted.given_up);
        let rejoined = std::mem::take(&mut self.rejoined);
        let stays_away =
            same && !self.following && self.ignoring || self.away && (rejoined || !queue.chosen);
        self.player.new_title(queue.start, false);
        if given_up || stays_away {
            self.stop_following();
        } else {
            self.follow(now, &title, seconds(queue.start));
            if wanted.is_some_and(|wanted| wanted.stay_paused) {
                self.call(SyncPlayCall::Pause);
            }
        }
        let fits = |early: &mut Order| early.playlist_item == title.playlist_item;
        if let Some(order) = self.early.take_if(fits) {
            self.order(now, order);
        }
    }

    /// Shows the title of the group here as well.
    fn follow(&mut self, now: Now, title: &Title, start: f64) {
        self.following = true;
        self.ignoring = false;
        self.away = false;
        let over = matches!(self.player.status(), FilmStatus::Ended | FilmStatus::Failed);
        // With an open request on the way, the app is about to replace the film it has.
        let is_open = self.film_item.as_ref() == Some(&title.item) && self.opens.is_empty();
        if is_open && !over {
            self.player.follow();
        } else {
            self.open(now, title.item.clone(), start);
        }
    }

    fn open(&mut self, now: Now, item_id: String, start_seconds: f64) {
        self.player.unfollow();
        self.opens.push_back(item_id.clone());
        self.opened_at = now.local;
        self.event(Event::Open {
            item_id,
            start_seconds,
        });
    }

    fn stop_following(&mut self) {
        self.following = false;
        self.player.unfollow();
        self.ignoring = true;
    }

    // --- The app ---

    fn attach(&mut self, now: Now, item: &str, film: Arc<dyn Film>) {
        let item = message::normal_id(item);
        self.attached_at = now.local;
        let again = self.film_item.replace(item.clone()).as_ref() == Some(&item);
        let asked = self.opens.iter().position(|open| *open == item);
        if let Some(at) = asked {
            self.opens.drain(..=at);
        }
        let dropped = self
            .dropped
            .take()
            .is_some_and(|(at, items)| now.local - at < SWITCHING && items.contains(&item));
        let is_title = self.title.as_ref().is_some_and(|title| title.item == item);
        // A title that was replaced while the app opened it. The next one follows.
        let outdated = !self.opens.is_empty() || asked.is_some() && !is_title;
        if is_title && !outdated {
            self.player.attach(now, film, true);
            if !self.following {
                self.player.owe();
            }
            self.following = true;
            self.ignoring = false;
            self.away = false;
            self.chosen = false;
            return;
        }
        self.player.attach(now, film, false);
        if let Some(title) = self.title.clone().filter(|_| dropped) {
            self.chosen = false;
            let start = self.player.expected(now);
            self.follow(now, &title, start);
            return;
        }
        // Another audio track of a film that is watched alone, for example.
        if asked.is_some() || again {
            self.chosen &= again;
            return;
        }
        let wanted = self.wanted.as_ref().is_some_and(|w| w.item == item);
        self.chosen = !wanted && self.joined;
        if self.chosen {
            self.opens.clear();
            self.away = false;
        } else if !self.joined {
            // The title of the group wins later.
            self.opens.clear();
            self.following = false;
        }
    }

    fn film_changed(&mut self, now: Now, status: FilmStatus) {
        let before = self.player.status();
        self.player.changed(now, status);
        if status == FilmStatus::Playing {
            self.held = false;
        }
        if status == FilmStatus::Failed && !self.opens.is_empty() {
            self.opens.clear();
            self.stop_following();
            return;
        }
        if before == status || !self.player.has_film() {
            return;
        }
        match status {
            FilmStatus::Ended if self.player.follows() => {
                let title = self.title.as_ref().filter(|title| title.has_next);
                if let Some(id) = title.map(|title| title.playlist_item.clone()) {
                    self.next_at = Some((now.local + self.spread(now, NEXT_SPREAD), id));
                }
            }
            FilmStatus::Failed if self.player.follows() || self.chosen => {
                self.chosen = false;
                self.stop_following();
            }
            _ => {}
        }
    }

    fn detach(&mut self, now: Now) {
        let over = matches!(self.player.status(), FilmStatus::Ended | FilmStatus::Failed);
        self.away |= self.following && !over;
        self.player.detach();
        let item = self.film_item.take();
        self.chosen = false;
        self.held = false;
        // Another title that was asked for is still to come.
        if let Some(wanted) = self
            .wanted
            .as_mut()
            .filter(|w| Some(&w.item) == item.as_ref())
        {
            wanted.given_up = true;
            self.away = true;
        }
        let opens = std::mem::take(&mut self.opens);
        self.dropped = (!opens.is_empty()).then_some((now.local, opens));
        if self.title.is_some() {
            self.stop_following();
        }
    }

    fn request(&mut self, now: Now, request: Request) {
        if self.group.is_none() || self.move_own_film(now, &request) {
            return;
        }
        if !self.joined {
            self.problem(Problem::Connection);
            return;
        }
        if let Request::Open {
            item_id,
            start_seconds,
        } = request
        {
            let item = message::normal_id(&item_id);
            if self.film_item.as_ref() == Some(&item) {
                // Attached just before, and already on its way to the others.
                self.chosen = false;
            }
            self.want(item, ticks(start_seconds), false, false);
            return;
        }
        let Some(title) = self.title.clone() else {
            if self.stopped && matches!(request, Request::Play | Request::Follow) {
                self.ask(SyncPlayCall::Unpause);
            }
            return;
        };
        match request {
            Request::Open { .. } => {}
            // After an error the server starts the title from the beginning.
            Request::Play if self.state == GroupState::Idle => {
                let start = ticks(self.player.expected(now));
                self.want(title.item, start, false, false);
            }
            Request::Play if self.belongs_to_jump(now) => {}
            Request::Play if self.is_at_the_end(&title) => self.seek(now, 0),
            Request::Play => self.ask(SyncPlayCall::Unpause),
            Request::Pause => {
                self.jumped_at = None;
                self.asked_pause = true;
                self.ask(SyncPlayCall::Pause);
            }
            Request::Seek { seconds } => self.seek(now, ticks(seconds)),
            // Without a title to go to, the server would end what it is doing.
            Request::Next if title.has_next => self.ask(SyncPlayCall::Next(title.playlist_item)),
            Request::Previous if title.has_previous => {
                self.ask(SyncPlayCall::Previous(title.playlist_item));
            }
            Request::Next | Request::Previous => {}
            Request::Follow if self.following => {}
            Request::Follow => {
                let start = self.player.expected(now);
                self.player.owe();
                self.follow(now, &title, start);
            }
        }
    }

    fn seek(&mut self, now: Now, position: i64) {
        self.jumped_at = self.wants_play.then_some(now.local);
        self.ask(SyncPlayCall::Seek(position));
    }

    /// The group goes on by itself after a jump. The server would take one more request to play
    /// as the wish not to wait for anybody.
    fn belongs_to_jump(&self, now: Now) -> bool {
        let recent = |at: i64| now.local - at < WITH_SEEK;
        self.wants_play && self.jumped_at.is_some_and(recent)
    }

    /// For the server the group is still playing.
    fn is_at_the_end(&self, title: &Title) -> bool {
        self.player.follows()
            && self.player.status() == FilmStatus::Ended
            && !title.has_next
            && self.state != GroupState::Waiting
    }

    /// Without a connection, and for a film that is not that of the group, nobody else is
    /// asked. Otherwise the film could not even be paused. False if the group has to decide.
    fn move_own_film(&mut self, now: Now, request: &Request) -> bool {
        let position = self.player.position();
        let ended = self.player.status() == FilmStatus::Ended;
        if ended && !self.joined && self.player.follows() {
            let start = match request {
                Request::Play | Request::Follow => 0.0,
                Request::Seek { seconds } => *seconds,
                _ => return false,
            };
            self.player.restart(now, start);
            self.set_state(now, GroupState::Playing);
            return true;
        }
        let play = match request {
            Request::Play => true,
            Request::Pause => false,
            Request::Seek { .. } => self.player.status() != FilmStatus::Paused,
            _ => return false,
        };
        let target = match request {
            Request::Seek { seconds } => Some(*seconds),
            _ => position,
        };
        let is_open = self.opens.is_empty() && self.player.has_film();
        let Some(target) = target.filter(|_| is_open) else {
            return false;
        };
        if self.player.follows() {
            if self.joined {
                return false;
            }
            // As if the group had said it. Its real state follows when the connection is back.
            self.player.order_alone(now, play, ticks(target));
            self.set_state(
                now,
                if play {
                    GroupState::Playing
                } else {
                    GroupState::Paused
                },
            );
            return true;
        }
        let decides = self.chosen || self.wanted.is_some() || self.following;
        if self.joined && decides && self.title.is_some() {
            return false;
        }
        self.player.move_alone(now, play, target);
        true
    }

    fn want(&mut self, item: String, start: i64, paused: bool, stay_paused: bool) {
        // The film may still be held for the title before.
        let paused = paused || self.wanted.as_ref().is_some_and(|old| old.paused);
        self.wanted = Some(Wanted {
            item: item.clone(),
            sent: None,
            start,
            alone: false,
            paused,
            stay_paused,
            given_up: false,
        });
        let alone = false;
        self.out.push(Output::Job(Job::Open { item, start, alone }));
    }

    // --- Results of the network ---

    fn done(&mut self, now: Now, job: Job, result: Result<(), Error>) {
        let Err(error) = result else {
            match (job, &mut self.wanted) {
                (Job::Open { item, alone, .. }, Some(wanted)) if wanted.item == item => {
                    wanted.sent = Some(now.local);
                    wanted.alone |= alone;
                }
                (
                    Job::Call {
                        call: SyncPlayCall::Ready(_),
                        ..
                    },
                    _,
                ) => self.unheard = 0,
                _ => {}
            }
            return;
        };
        let call = match job {
            Job::Look => return,
            Job::Open { item, .. } => {
                let problem = match error {
                    Error::NotFound => Problem::NoLibraryAccess,
                    Error::Forbidden => Problem::Connection,
                    _ => Problem::of(&error),
                };
                if self.wanted.as_ref().is_some_and(|w| w.item == item) {
                    self.refused(problem);
                }
                if matches!(error, Error::Forbidden) {
                    self.lost(now);
                }
                return;
            }
            Job::Call { call, asked } => {
                if asked && !matches!(error, Error::Forbidden) {
                    self.problem(Problem::of(&error));
                }
                call
            }
        };
        match call {
            SyncPlayCall::Create(_) | SyncPlayCall::Join(_) => {
                let problem = Problem::of(&error);
                if self.group.is_none() || problem != Problem::Connection {
                    self.out.push(Output::Over(problem));
                } else if !self.joined {
                    self.join_sent = None;
                    self.join_at = Some(now.local + JOIN_AGAIN);
                }
            }
            // The server says it this way when it does not know this app in any group.
            _ if matches!(error, Error::Forbidden) => self.lost(now),
            // The others wait for this.
            SyncPlayCall::Ready(_)
                if self.joined && self.player.is_settled() && self.unheard < READY_TRIES =>
            {
                self.unheard += 1;
                self.player.ask(now);
            }
            SyncPlayCall::IgnoreWait(ignore) if self.ignoring_told == Some(ignore) => {
                self.ignoring_told = None;
                self.ignoring_at = now.local + IGNORE_AGAIN;
            }
            _ => {}
        }
    }

    /// The title of this app did not become that of the group.
    fn refused(&mut self, problem: Problem) {
        let Some(wanted) = self.wanted.take() else {
            return;
        };
        self.problem(problem);
        if self.player.follows() {
            return;
        }
        if wanted.paused {
            self.player.resume();
        }
        if self.film_item.as_ref() == Some(&wanted.item) && self.title.is_some() {
            self.stop_following();
        }
    }

    fn look(&mut self, now: Now) {
        self.looked = Some((now.local, self.state_changes));
        self.out.push(Output::Job(Job::Look));
    }

    /// Some changes come without a message, such as the end of waiting in a paused group.
    fn compare(&mut self, now: Now, groups: Vec<SyncPlayGroup>) {
        if std::mem::take(&mut self.searching) {
            self.search(now, &groups);
            return;
        }
        let Some(group) = &mut self.group else {
            return;
        };
        let found = groups
            .into_iter()
            .find(|found| message::normal_id(&found.id) == group.id);
        let Some(found) = found.filter(|_| self.joined) else {
            return;
        };
        group.participants = found.participants;
        let current = self
            .looked
            .is_some_and(|(_, changes)| changes == self.state_changes);
        let Some(state) = message::state(&found.state).filter(|_| current) else {
            return;
        };
        match (self.state, state) {
            (before, now) if before == now => {}
            (GroupState::Waiting, state) => {
                self.set_state(now, state);
                let missed = self.player.is_settled() && !self.player.runs();
                if state == GroupState::Playing && missed {
                    self.player.ask(now);
                }
            }
            // Somebody has joined a paused group.
            (GroupState::Paused, GroupState::Waiting) => self.set_state(now, state),
            (GroupState::Playing, GroupState::Waiting) if self.player.runs() => {
                let at = now.local + STUCK + self.spread(now, STUCK_SPREAD);
                self.rescue_at.get_or_insert(at);
            }
            _ => {}
        }
    }

    // --- Time ---

    fn check_opening(&mut self, now: Now) {
        if self.opens.is_empty() {
            return;
        }
        let item = self.title.as_ref().map(|title| title.item.as_str());
        let shown = self.film_item.as_deref() == item && self.attached_at >= self.opened_at;
        if shown && now.local - self.attached_at > SKIPPED {
            self.opens.clear();
            self.player.follow();
        } else if now.local - self.opened_at > OPEN_TIMEOUT {
            self.opens.clear();
            self.stop_following();
        }
    }

    fn check_choice(&mut self, now: Now) {
        let loaded = !matches!(
            self.player.status(),
            FilmStatus::Loading | FilmStatus::Failed | FilmStatus::Ended
        );
        if self.chosen && loaded {
            let found = self.film_item.clone().zip(self.player.position());
            if let Some((item, position)) = found {
                self.chosen = false;
                let stay_paused = self.player.status() == FilmStatus::Paused && !self.held;
                if !stay_paused {
                    self.held = true;
                    self.player.pause(now);
                }
                self.want(item, ticks(position), !stay_paused, stay_paused);
            }
        }
        let sent = self.wanted.as_ref().and_then(|wanted| wanted.sent);
        if sent.is_none_or(|sent| now.local - sent <= QUEUE_TIMEOUT) {
            return;
        }
        // The server refuses all titles because of a single one. It may be a later episode.
        if let Some(wanted) = self.wanted.as_mut().filter(|wanted| !wanted.alone) {
            wanted.alone = true;
            wanted.sent = None;
            let (item, start) = (wanted.item.clone(), wanted.start);
            let alone = true;
            self.out.push(Output::Job(Job::Open { item, start, alone }));
            return;
        }
        self.refused(Problem::NoLibraryAccess);
        self.look(now);
    }

    fn check_waiting(&mut self, now: Now) {
        let prepares = self.player.follows() && !self.player.is_settled();
        if self.state != GroupState::Waiting || prepares {
            return;
        }
        if self.player.follows() && self.player.runs() && now.local - self.waiting_since > NO_ORDER
        {
            self.player.ask(now);
        }
        let last = self.looked.map_or(self.waiting_since, |(at, _)| at);
        if now.local - last.max(self.waiting_since) > LOOK_EVERY {
            self.look(now);
        }
    }

    /// A different time for every app. The clocks of two computers are never the same.
    fn spread(&self, now: Now, most: i64) -> i64 {
        // The ticks are finer than what the clocks agree on.
        (now.local / 7).rem_euclid(most)
    }

    fn check_next(&mut self, now: Now) {
        if let Some((_, id)) = self.next_at.take_if(|next| now.local >= next.0) {
            let current = self.title.as_ref().map(|title| &title.playlist_item);
            if current == Some(&id) {
                self.call(SyncPlayCall::Next(id));
            }
        }
    }

    fn check_stuck(&mut self, now: Now) {
        if self.unexplained_at.is_some_and(|at| now.local >= at) {
            let wants_play = self.wants_play;
            self.set_state(now, GroupState::Waiting);
            self.wants_play = wants_play;
        }
        if self.state != GroupState::Playing || !self.player.is_settled() || !self.player.runs() {
            self.rescue_at = None;
            return;
        }
        if self.rescue_at.take_if(|at| now.local >= *at).is_some() {
            let position = ticks(self.player.expected(now));
            self.call(SyncPlayCall::Seek(position));
            if std::mem::take(&mut self.asked_pause) {
                self.call(SyncPlayCall::Pause);
            }
        }
        let last = self.looked.map_or(0, |(at, _)| at);
        if now.local - last > LOOK_WHILE_PLAYING {
            self.look(now);
        }
    }

    /// Passes on what the player has to say.
    fn listen(&mut self, now: Now) {
        for said in self.player.take_said() {
            let Some(title) = self.title.clone().filter(|_| self.joined) else {
                continue;
            };
            let moment = |position| SyncPlayMoment {
                when: now.server,
                position,
                playing: false,
                playlist_item: title.playlist_item.clone(),
            };
            match said {
                Said::Buffering(position) => self.call(SyncPlayCall::Buffering(moment(position))),
                Said::Ready(position) => self.call(SyncPlayCall::Ready(moment(position))),
                Said::Hopeless => self.ignoring = true,
                Said::Reopen if self.following => {
                    let start = self.player.expected(now);
                    self.open(now, title.item, start);
                }
                Said::Reopen => {}
            }
        }
    }
}
