//! The behaviour of a Jellyfin server towards one group, as far as this app depends on it.
//! Written from the messages it exchanges, in the time that the test gives it.

use maggi_jellyfin::time::{TICKS_PER_SECOND, format_utc};
use maggi_jellyfin::{SyncPlayCall, SyncPlayMoment};
use serde_json::{Value, json};

const TOLERANCE: i64 = TICKS_PER_SECOND / 2;
pub const GROUP: &str = "11111111-0000-0000-0000-00000000000a";
const NOBODY: &str = "00000000-0000-0000-0000-000000000000";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Waiting,
    Paused,
    Playing,
}

struct Member {
    session: usize,
    buffering: bool,
    ignored: bool,
}

enum To {
    One(usize),
    All,
    Others(usize),
    Ready,
}

pub struct TestServer {
    pub exists: bool,
    name: String,
    pub state: State,
    members: Vec<Member>,
    queue: Vec<(String, String)>,
    index: usize,
    entries: u32,
    updated: i64,
    /// Where the group was at which time.
    position: i64,
    activity: i64,
    resume: bool,
    before_waiting: State,
    /// Somebody has started without waiting for everybody.
    forced: bool,
    /// The server does not know how long the titles are.
    pub no_length: bool,
    /// Somebody may not see this title.
    pub hidden: Option<String>,
    now: i64,
    outbox: Vec<(usize, String)>,
    pub log: Vec<(usize, SyncPlayCall)>,
}

impl TestServer {
    pub fn new() -> Self {
        Self {
            exists: false,
            name: String::new(),
            state: State::Idle,
            members: Vec::new(),
            queue: Vec::new(),
            index: 0,
            entries: 0,
            updated: 0,
            position: 0,
            activity: 0,
            resume: false,
            before_waiting: State::Idle,
            forced: false,
            no_length: false,
            hidden: None,
            now: 0,
            outbox: Vec::new(),
            log: Vec::new(),
        }
    }

    pub fn title(&self) -> Option<&str> {
        self.queue.get(self.index).map(|entry| entry.1.as_str())
    }

    pub fn count(&self, session: usize, matches: impl Fn(&SyncPlayCall) -> bool) -> usize {
        let of_session = self.log.iter().filter(|(from, _)| *from == session);
        of_session.filter(|(_, call)| matches(call)).count()
    }

    pub fn members(&self) -> usize {
        self.members.len()
    }

    pub fn groups(&self) -> Value {
        if self.exists {
            json!([self.info()])
        } else {
            json!([])
        }
    }

    /// False if this session is in no group, which the server answers with 403.
    pub fn call(&mut self, now: i64, from: usize, call: &SyncPlayCall) -> bool {
        self.now = now;
        self.log.push((from, call.clone()));
        let is_member = self.members.iter().any(|m| m.session == from);
        match call {
            SyncPlayCall::Create(name) => {
                self.leave(from);
                self.name = name.trim().to_owned();
                self.exists = true;
                self.state = State::Idle;
                self.queue.clear();
                self.join(from);
            }
            SyncPlayCall::Join(id)
                if self.exists && id.replace('-', "") == GROUP.replace('-', "") =>
            {
                self.join(from);
            }
            SyncPlayCall::Join(_) => {
                self.update(To::One(from), NOBODY, "GroupDoesNotExist", json!(""))
            }
            _ if !is_member => return false,
            SyncPlayCall::Leave => self.leave(from),
            call => self.member_call(from, call),
        }
        true
    }

    pub fn take(&mut self) -> Vec<(usize, String)> {
        std::mem::take(&mut self.outbox)
    }

    pub fn leave(&mut self, from: usize) {
        if !self.members.iter().any(|m| m.session == from) {
            return;
        }
        self.members.retain(|m| m.session != from);
        self.update(To::One(from), GROUP, "GroupLeft", json!(GROUP));
        self.update(To::All, GROUP, "UserLeft", json!(format!("user{from}")));
        self.exists = !self.members.is_empty();
        self.go_on_if_ready();
    }

    fn info(&self) -> Value {
        let names: Vec<String> = self
            .members
            .iter()
            .map(|m| format!("user{}", m.session))
            .collect();
        json!({
            "GroupId": GROUP, "GroupName": self.name, "State": format!("{:?}", self.state),
            "Participants": names, "LastUpdatedAt": format_utc(self.now),
        })
    }

    fn join(&mut self, from: usize) {
        if !self.members.iter().any(|m| m.session == from) {
            self.members.push(Member {
                session: from,
                buffering: false,
                ignored: false,
            });
        }
        let info = self.info();
        self.update(To::One(from), GROUP, "GroupJoined", info);
        self.update(
            To::Others(from),
            GROUP,
            "UserJoined",
            json!(format!("user{from}")),
        );
        match self.state {
            State::Idle => self.command(To::One(from), "Stop", self.activity),
            _ => {
                self.wait();
                self.send_queue(To::One(from), "NewPlaylist");
                self.set_buffering(from, true);
                self.command(To::Ready, "Pause", self.activity);
            }
        }
    }

    /// Stops a playing group where it is.
    fn wait(&mut self) {
        if self.state == State::Waiting {
            return;
        }
        self.before_waiting = self.state;
        self.resume = self.state == State::Playing;
        if self.state == State::Playing {
            self.position += (self.now - self.activity).max(0);
            self.activity = self.now;
        }
        self.state = State::Waiting;
    }

    fn member_call(&mut self, from: usize, call: &SyncPlayCall) {
        match call {
            SyncPlayCall::Queue { items, start } => {
                let hidden = self
                    .hidden
                    .as_ref()
                    .is_some_and(|hidden| items.contains(hidden));
                if hidden || items.is_empty() {
                    // Says nothing, and forgets what it was waiting for.
                    if self.state == State::Waiting {
                        self.state = State::Idle;
                    }
                    return;
                }
                self.wait();
                self.queue.clear();
                for item in items {
                    self.entries += 1;
                    self.queue
                        .push((format!("entry{}", self.entries), item.clone()));
                }
                self.start_title(0, *start, "NewPlaylist");
            }
            SyncPlayCall::Next(id) | SyncPlayCall::Previous(id) => {
                let forward = matches!(call, SyncPlayCall::Next(_));
                let next = if forward {
                    Some(self.index + 1)
                } else {
                    self.index.checked_sub(1)
                };
                let current = self
                    .queue
                    .get(self.index)
                    .is_some_and(|entry| entry.0 == *id);
                match next.filter(|next| *next < self.queue.len()) {
                    _ if !current => self.wait(),
                    Some(next) => {
                        self.wait();
                        self.start_title(
                            next,
                            0,
                            if forward { "NextItem" } else { "PreviousItem" },
                        );
                    }
                    None if self.state == State::Waiting => self.state = State::Idle,
                    None => {}
                }
            }
            SyncPlayCall::Unpause => match self.state {
                State::Idle => {
                    self.wait();
                    self.start_title(self.index, 0, "NewPlaylist");
                }
                State::Waiting if !self.resume => {
                    self.resume = true;
                    self.say_state("Unpause");
                }
                State::Waiting => {
                    self.members.iter_mut().for_each(|m| m.buffering = false);
                    self.play("Unpause");
                    self.forced = true;
                }
                State::Paused => self.play("Unpause"),
                State::Playing => self.command(To::One(from), "Unpause", self.activity),
            },
            SyncPlayCall::Pause => match self.state {
                State::Idle => self.command(To::One(from), "Stop", self.activity),
                State::Waiting => {
                    self.resume = false;
                    self.say_state("Pause");
                }
                State::Paused => self.command(To::One(from), "Pause", self.activity),
                State::Playing => {
                    self.position += (self.now - self.activity).max(0);
                    self.activity = self.now;
                    self.state = State::Paused;
                    self.command(To::All, "Pause", self.activity);
                    self.say_state("Pause");
                }
            },
            SyncPlayCall::Seek(position) if self.state != State::Idle => {
                self.wait();
                self.position = *position;
                self.activity = self.now;
                self.command(To::All, "Seek", self.activity);
                self.members.iter_mut().for_each(|m| m.buffering = true);
                self.say_state("Seek");
            }
            SyncPlayCall::Buffering(moment) => self.buffering(from, moment),
            SyncPlayCall::Ready(moment) => self.ready(from, moment),
            SyncPlayCall::IgnoreWait(ignore) => {
                let member = self.members.iter_mut().find(|m| m.session == from);
                member.unwrap().ignored = *ignore;
                self.go_on_if_ready();
            }
            _ => {}
        }
    }

    fn start_title(&mut self, index: usize, position: i64, reason: &str) {
        self.index = index;
        self.position = position;
        self.activity = self.now;
        self.updated = self.now;
        self.resume = true;
        self.send_queue(To::All, reason);
        self.members.iter_mut().for_each(|m| m.buffering = true);
    }

    fn is_current(&self, moment: &SyncPlayMoment) -> bool {
        let current = self.queue.get(self.index);
        current.is_some_and(|entry| entry.0 == moment.playlist_item)
    }

    fn buffering(&mut self, from: usize, moment: &SyncPlayMoment) {
        if self.state == State::Idle || self.state == State::Playing && self.forced {
            return;
        }
        let before = self.state;
        self.wait();
        self.set_buffering(from, true);
        if !self.is_current(moment) {
            self.send_queue(To::One(from), "SetCurrentItem");
            return;
        }
        if before == State::Playing {
            self.command(To::Ready, "Pause", self.activity);
        } else if !self.resume {
            self.command(To::One(from), "Pause", self.activity);
        }
        self.say_state("Buffer");
    }

    fn ready(&mut self, from: usize, moment: &SyncPlayMoment) {
        match self.state {
            State::Idle => return self.command(To::One(from), "Stop", self.activity),
            State::Playing => return self.command(To::One(from), "Unpause", self.activity),
            State::Paused => return self.command(To::One(from), "Pause", self.activity),
            State::Waiting => {}
        }
        if !self.is_current(moment) {
            self.send_queue(To::One(from), "SetCurrentItem");
            self.set_buffering(from, true);
            return;
        }
        let position = if self.no_length { 0 } else { moment.position };
        let behind = self.position - position;
        if behind.abs() > TOLERANCE {
            self.set_buffering(from, true);
            self.command(To::One(from), "Seek", self.activity);
            self.say_state("Ready");
            return;
        }
        self.set_buffering(from, false);
        if !self.is_waiting_for_somebody() {
            self.go_on_if_ready();
        } else if self.resume {
            self.command(To::One(from), "Pause", self.now + behind);
        }
    }

    fn is_waiting_for_somebody(&self) -> bool {
        self.members.iter().any(|m| m.buffering && !m.ignored)
    }

    fn go_on_if_ready(&mut self) {
        if self.state != State::Waiting || self.is_waiting_for_somebody() {
            return;
        }
        if self.resume {
            self.play("Ready");
            return;
        }
        self.state = State::Paused;
        // In a group that never played, nobody is told.
        if self.before_waiting != State::Idle {
            self.command(To::All, "Pause", self.activity);
            self.say_state("Ready");
        }
    }

    fn play(&mut self, reason: &str) {
        self.forced = false;
        self.state = State::Playing;
        self.activity = self.now + TICKS_PER_SECOND / 2;
        self.command(To::All, "Unpause", self.activity);
        self.say_state(reason);
    }

    fn set_buffering(&mut self, session: usize, buffering: bool) {
        let member = self.members.iter_mut().find(|m| m.session == session);
        member.unwrap().buffering = buffering;
    }

    fn receivers(&self, to: &To) -> Vec<usize> {
        let all = self.members.iter();
        match to {
            To::One(session) => vec![*session],
            To::All => all.map(|m| m.session).collect(),
            To::Others(except) => all.map(|m| m.session).filter(|s| s != except).collect(),
            To::Ready => all.filter(|m| !m.buffering).map(|m| m.session).collect(),
        }
    }

    fn say_state(&mut self, reason: &str) {
        let data = json!({ "State": format!("{:?}", self.state), "Reason": reason });
        self.update(To::All, GROUP, "StateUpdate", data);
    }

    fn send_queue(&mut self, to: To, reason: &str) {
        let list: Vec<Value> = self
            .queue
            .iter()
            .map(|(entry, item)| json!({ "PlaylistItemId": entry, "ItemId": item }))
            .collect();
        let data = json!({
            "Reason": reason, "LastUpdate": format_utc(self.updated), "Playlist": list,
            "PlayingItemIndex": self.index, "StartPositionTicks": self.position,
            "IsPlaying": false, "ShuffleMode": "Sorted", "RepeatMode": "RepeatNone",
        });
        self.update(to, GROUP, "PlayQueue", data);
    }

    fn update(&mut self, to: To, group: &str, kind: &str, data: Value) {
        let data = json!({ "GroupId": group, "Type": kind, "Data": data });
        self.send(&to, "SyncPlayGroupUpdate", &data);
    }

    fn command(&mut self, to: To, command: &str, when: i64) {
        let entry = self.queue.get(self.index).map_or(NOBODY, |entry| &entry.0);
        let data = json!({
            "GroupId": GROUP, "Command": command, "PlaylistItemId": entry,
            "When": format_utc(when), "PositionTicks": self.position,
            "EmittedAt": format_utc(self.now),
        });
        self.send(&to, "SyncPlayCommand", &data);
    }

    fn send(&mut self, to: &To, kind: &str, data: &Value) {
        let text = json!({ "MessageType": kind, "MessageId": "m", "Data": data }).to_string();
        for session in self.receivers(to) {
            self.outbox.push((session, text.clone()));
        }
    }
}
