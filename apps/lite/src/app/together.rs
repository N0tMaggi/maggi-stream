//! Watching in step with others. The engine in `maggi_together` decides when the film moves,
//! here is what the app shows about the group and how it asks for something.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use maggi_together::{Event, Group, GroupState, Problem, Request, Status, Together};

use super::browse::{Load, Page};
use super::{App, GroupAction, PlayerAction};
use crate::format;
use crate::jobs::Remote;
use crate::player::{Panel, Phase, RESTART_AFTER};
use crate::text::together_problem;
use crate::ui::{ScrollId, Timer};

/// Somebody else may create a group while the list is open.
const REFRESH: u32 = 5000;
/// Every jump makes the group wait for a moment, that is not worth a message.
const WAITING_AFTER: u32 = 800;
const HINT: u32 = 4000;
const LONG_HINT: u32 = 8000;
/// How long a jump may take to come back as an order for everybody.
const ON_ITS_WAY: Duration = Duration::from_millis(1500);
/// Everybody loads anew at every jump, so a held key must not send each of its repeats.
const BETWEEN_JUMPS: u32 = 400;
/// How long the server may take to hear that this app leaves.
pub const LEAVE_PATIENCE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Busy {
    Creating,
    /// The id of the group.
    Joining(String),
}

pub struct Company {
    engine: Together,
    pub status: Status,
    pub groups: Load<Vec<Group>>,
    pub busy: Option<Busy>,
    /// Why creating or joining did not work.
    pub problem: Option<Problem>,
    /// The group has been waiting for somebody for a while.
    pub waiting: bool,
    /// A short message that goes away by itself.
    pub hint: Option<String>,
    /// Counts the sign-ins and sign-outs. Answers for another one are dropped.
    session: u64,
    /// The last look at the list, older answers are dropped.
    look: u64,
    /// Whether the film ran before the group started to wait.
    played: bool,
    /// Whether the film shall run, until the group has answered.
    wanted: Option<bool>,
    /// Where the group shall jump to.
    target: Option<(f64, Instant)>,
    jumps: Jumps,
}

/// Lets a jump through at once and then only the last one of every pause.
#[derive(Default)]
struct Jumps {
    pausing: bool,
    next: Option<f64>,
}

impl Jumps {
    /// Returns where to jump now. The pause starts with it.
    fn ask(&mut self, seconds: f64) -> Option<f64> {
        if self.pausing {
            self.next = Some(seconds);
            return None;
        }
        self.pausing = true;
        Some(seconds)
    }

    /// The pause is over. The next one starts if there is another jump.
    fn rested(&mut self) -> Option<f64> {
        let next = self.next.take();
        self.pausing = next.is_some();
        next
    }
}

impl Company {
    pub fn new(remote: Remote) -> Self {
        Self {
            engine: Together::new(move |event| remote.post(move |app| app.together_event(event))),
            status: Status::default(),
            groups: Load::Pending,
            busy: None,
            problem: None,
            waiting: false,
            hint: None,
            session: 0,
            look: 0,
            played: false,
            wanted: None,
            target: None,
            jumps: Jumps::default(),
        }
    }

    pub fn engine(&self) -> &Together {
        &self.engine
    }

    pub fn is_active(&self) -> bool {
        self.status.group.is_some()
    }

    /// Whether the film in the player is the one of the group. Otherwise it goes on alone,
    /// also inside a group, for example when the others may not see it.
    pub fn is_in_step(&self) -> bool {
        self.is_active() && self.status.following
    }

    /// Whether the film of the group goes on without this app.
    pub fn can_follow(&self) -> bool {
        self.is_active() && !self.status.following && self.status.item_id.is_some()
    }

    /// Whether the group plays or has just been asked to. `None` if the film is on its own.
    pub fn plays(&self) -> Option<bool> {
        self.is_in_step().then(|| {
            self.wanted.unwrap_or(match self.status.state {
                GroupState::Playing => true,
                GroupState::Waiting => self.played && !self.waiting,
                GroupState::Idle | GroupState::Paused => false,
            })
        })
    }

    /// The place the group is about to jump to.
    pub fn target(&self) -> Option<f64> {
        let (target, asked) = self.target?;
        (self.is_in_step() && asked.elapsed() < ON_ITS_WAY).then_some(target)
    }
}

/// What the player knows when somebody uses its controls.
#[derive(Debug, Clone, Copy)]
struct Now {
    position: f64,
    ended: bool,
    plays: bool,
    /// What the server says, `plays` is already ahead of it.
    paused: bool,
    has_previous: bool,
}

/// What a control means for the group. `None` if it only concerns this app. Jumps stay
/// actions of the player, as it knows how long the film is.
fn requests(action: &PlayerAction, now: Now) -> Option<Vec<Request>> {
    // A group that is not paused goes on after a jump once everybody is ready. To play before
    // that would start it without them.
    let again = || {
        let play = now.paused.then_some(Request::Play);
        let start = Request::Seek { seconds: 0.0 };
        std::iter::once(start).chain(play).collect()
    };
    Some(match action {
        PlayerAction::TogglePlay if now.ended => again(),
        PlayerAction::TogglePlay if now.plays => vec![Request::Pause],
        PlayerAction::TogglePlay => vec![Request::Play],
        PlayerAction::Restart => again(),
        PlayerAction::Next => vec![Request::Next],
        PlayerAction::Previous if now.has_previous && now.position < RESTART_AFTER => {
            vec![Request::Previous]
        }
        PlayerAction::Previous => vec![Request::Seek { seconds: 0.0 }],
        // The engine uses the speed to catch up with the others.
        PlayerAction::Speed(_) | PlayerAction::Faster(_) => Vec::new(),
        _ => return None,
    })
}

/// Every name once, with the number of devices.
pub fn people(participants: &[String]) -> Vec<(&str, u32)> {
    let mut people = BTreeMap::new();
    for name in participants {
        *people.entry(name.as_str()).or_default() += 1;
    }
    people.into_iter().collect()
}

/// Ids come with or without dashes.
pub fn same_id(a: &str, b: &str) -> bool {
    let plain = |id: &str| id.replace('-', "").to_lowercase();
    plain(a) == plain(b)
}

impl App {
    /// Tells the engine who is signed in. Another user or nobody leaves the group.
    pub fn together_for_session(&mut self) {
        let client = self.session.client();
        let client = client.filter(|client| client.session().is_some()).cloned();
        self.change_together_client(client);
    }

    /// Does not wait until the group knows it, see [`Self::after_leaving`].
    pub fn end_together(&mut self) {
        self.change_together_client(None);
    }

    /// Runs `work` away from the window thread once the group knows that this app has left,
    /// which still needs the old token.
    pub fn after_leaving(&self, work: impl FnOnce() + Send + 'static) {
        let engine = self.together.engine.clone();
        self.remote.run(
            move || {
                engine.close(LEAVE_PATIENCE);
                work();
            },
            |_, ()| {},
        );
    }

    fn change_together_client(&mut self, client: Option<maggi_jellyfin::Client>) {
        let company = &mut self.together;
        // Otherwise the engine waits here until the server has answered.
        company.engine.leave();
        company.engine.set_client(client);
        company.session += 1;
        company.look += 1;
        company.groups = Load::Pending;
        company.busy = None;
        company.problem = None;
        company.hint = None;
        self.window.stop_timer(Timer::Groups);
        self.window.stop_timer(Timer::Hint);
        self.take_status(Status::default());
    }

    // --- Events of the engine ---

    fn together_event(&mut self, event: Event) {
        // What was still on its way when somebody has signed out or left.
        let status = self.together.engine.status();
        let gone = status.group.is_none();
        if self.browse.is_none() || self.quitting {
            return;
        }
        match event {
            // The current one, older ones may still be waiting here.
            Event::Status { .. } => self.take_status(status),
            Event::Open { .. } | Event::Stop | Event::Joined { .. } | Event::Left { .. }
                if gone => {}
            Event::Open {
                item_id,
                start_seconds,
            } => self.open_for_group(item_id, start_seconds),
            Event::Stop => self.leave_player(),
            Event::Joined { name } => {
                self.show_hint(
                    (self.text.together_joined)(&format::short_name(&name)),
                    HINT,
                );
            }
            Event::Left { name } => {
                self.show_hint((self.text.together_left)(&format::short_name(&name)), HINT);
            }
            Event::Problem { problem } => {
                self.together.wanted = None;
                self.forget_jump();
                self.show_hint(together_problem(self.text, problem).to_owned(), LONG_HINT);
            }
        }
        self.redraw();
    }

    fn take_status(&mut self, status: Status) {
        let company = &mut self.together;
        let before = std::mem::replace(&mut company.status, status);
        let was_active = before.group.is_some();
        let is_active = company.is_active();
        let was_in_step = was_active && before.following;
        let changed_step = was_in_step != company.is_in_step();
        let changed_title = before.item_id != company.status.item_id;
        if before.state != company.status.state || was_active != is_active {
            company.waiting = false;
            if company.status.state == GroupState::Waiting {
                self.window.set_timer(Timer::Waiting, WAITING_AFTER);
            } else {
                company.wanted = None;
                company.played = company.status.state == GroupState::Playing;
                self.window.stop_timer(Timer::Waiting);
            }
        }
        if was_active != is_active {
            self.together.problem = None;
            self.look_for_groups();
        }
        if changed_step || changed_title {
            self.forget_jump();
        }
        if changed_step {
            self.group_changed_player();
        }
        self.show_media();
        self.redraw();
    }

    pub fn show_hint(&mut self, hint: String, duration: u32) {
        self.together.hint = Some(hint);
        self.window.set_timer(Timer::Hint, duration);
        self.redraw();
    }

    pub fn hide_hint(&mut self) {
        self.together.hint = None;
    }

    pub fn show_waiting(&mut self) {
        let company = &mut self.together;
        company.waiting = company.status.state == GroupState::Waiting;
        company.wanted = None;
        self.show_media();
        self.redraw();
    }

    // --- The page and the panel ---

    fn shows_groups(&self) -> bool {
        match self.film_here() {
            Some(player) => player.panel == Some(Panel::Together),
            None => self
                .browse
                .as_ref()
                .is_some_and(|browse| matches!(browse.page, Page::Together)),
        }
    }

    /// Opens the list anew.
    pub fn open_groups(&mut self) {
        self.together.problem = None;
        self.together.groups = Load::Pending;
        self.look_for_groups();
    }

    /// Reads the groups as long as somebody looks at them.
    pub fn look_for_groups(&mut self) {
        self.window.stop_timer(Timer::Groups);
        if !self.shows_groups() || self.together.is_active() {
            return;
        }
        self.together.look += 1;
        let look = self.together.look;
        let engine = self.together.engine.clone();
        self.remote.run(
            move || engine.groups(),
            move |app, groups| {
                if app.together.look != look || !app.shows_groups() {
                    return;
                }
                app.together.groups = match groups {
                    Ok(groups) => Load::Ready(groups),
                    Err(problem) => Load::Failed(together_problem(app.text, problem).to_owned()),
                };
                app.window.set_timer(Timer::Groups, REFRESH);
                app.redraw();
            },
        );
    }

    pub fn default_group_name(&self) -> String {
        let user = self.session.user().map_or("", |user| user.name.as_str());
        (self.text.together_group_name)(user.trim())
    }

    pub fn group_action(&mut self, action: GroupAction) {
        match action {
            GroupAction::Create => {
                let name = self.default_group_name();
                self.enter_group(Busy::Creating, move |engine| engine.create(&name));
            }
            GroupAction::Join(id) => {
                let busy = Busy::Joining(id.clone());
                self.enter_group(busy, move |engine| engine.join(&id));
            }
            GroupAction::Refresh => self.open_groups(),
            GroupAction::Leave => {
                self.together.engine.leave();
                let status = self.together.engine.status();
                self.take_status(status);
            }
            GroupAction::Start => self.ask_group(Request::Play),
            GroupAction::Follow => self.ask_group(Request::Follow),
        }
    }

    fn enter_group(
        &mut self,
        busy: Busy,
        work: impl FnOnce(&Together) -> Result<(), Problem> + Send + 'static,
    ) {
        if self.together.busy.is_some() || self.together.is_active() {
            return;
        }
        self.together.busy = Some(busy);
        self.together.problem = None;
        let session = self.together.session;
        let engine = self.together.engine.clone();
        self.remote.run(
            move || work(&engine),
            move |app, answer| {
                if app.together.session != session {
                    return;
                }
                app.together.busy = None;
                match answer {
                    Ok(()) => {
                        let status = app.together.engine.status();
                        app.take_status(status);
                    }
                    Err(problem) if app.shows_groups() => {
                        app.together.problem = Some(problem);
                        app.look_for_groups();
                    }
                    Err(_) => {}
                }
                app.redraw();
            },
        );
    }

    // --- The film ---

    fn ask_group(&mut self, request: Request) {
        match request {
            Request::Seek { seconds } => return self.jump_group(seconds),
            Request::Play => self.together.wanted = Some(true),
            Request::Pause => self.together.wanted = Some(false),
            // The jump was meant for the title before.
            _ => self.forget_jump(),
        }
        // In the order somebody has asked for.
        if let Some(seconds) = self.together.jumps.next.take() {
            self.together.engine.request(Request::Seek { seconds });
        }
        self.together.engine.request(request);
    }

    fn jump_group(&mut self, seconds: f64) {
        self.together.target = Some((seconds, Instant::now()));
        if let Some(seconds) = self.together.jumps.ask(seconds) {
            self.send_jump(seconds);
        }
    }

    /// Sends what was asked for since the last jump.
    pub fn next_jump(&mut self) {
        if let Some(seconds) = self.together.jumps.rested() {
            self.together.target = Some((seconds, Instant::now()));
            self.send_jump(seconds);
        }
    }

    fn send_jump(&mut self, seconds: f64) {
        self.together.engine.request(Request::Seek { seconds });
        self.window.set_timer(Timer::Jump, BETWEEN_JUMPS);
    }

    fn forget_jump(&mut self) {
        self.together.target = None;
        self.together.jumps.next = None;
    }

    /// The one place where a control of the player becomes a wish for the group. Returns
    /// whether the group takes care of it.
    pub fn hand_to_group(&mut self, action: &PlayerAction) -> bool {
        let (Some(plays), Some(player)) = (self.together.plays(), &self.player) else {
            return false;
        };
        let now = Now {
            position: self.film_position(),
            ended: player.has_ended(),
            plays,
            paused: self.together.status.state == GroupState::Paused,
            has_previous: self.together.status.has_previous,
        };
        let Some(requests) = requests(action, now) else {
            return false;
        };
        for request in requests {
            self.ask_group(request);
        }
        true
    }

    /// Like [`Self::hand_to_group`], for a jump inside the film.
    pub fn seek_for_group(&mut self, seconds: f64) -> bool {
        let in_step = self.together.is_in_step();
        if in_step {
            self.ask_group(Request::Seek { seconds });
        }
        in_step
    }

    pub fn toggle_group_panel(&mut self) {
        let Some(player) = &mut self.player else {
            return;
        };
        let opens = player.panel != Some(Panel::Together);
        player.panel = opens.then_some(Panel::Together);
        self.scrolls.forget(ScrollId::Panel);
        if opens {
            self.open_groups();
        }
    }

    /// Whether another title follows, in the group or in the series.
    pub fn has_next(&self) -> bool {
        if self.together.is_in_step() {
            self.together.status.has_next
        } else {
            self.player
                .as_ref()
                .is_some_and(|player| player.next.is_some())
        }
    }

    /// What the button in the middle of the controls stands for.
    pub fn is_playing(&self) -> bool {
        self.player.as_ref().is_some_and(|player| {
            matches!(player.phase, Phase::Ready)
                && !player.has_ended()
                && self.together.plays().unwrap_or(player.is_active())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Now = Now {
        position: 100.0,
        ended: false,
        plays: true,
        paused: false,
        has_previous: true,
    };

    #[test]
    fn the_controls_ask_the_group() {
        let asked = |action, now| requests(&action, now).unwrap();
        let stopped = Now {
            plays: false,
            ..NOW
        };
        let start = Request::Seek { seconds: 0.0 };
        assert_eq!(asked(PlayerAction::TogglePlay, NOW), [Request::Pause]);
        assert_eq!(asked(PlayerAction::TogglePlay, stopped), [Request::Play]);
        assert_eq!(asked(PlayerAction::Next, NOW), [Request::Next]);
        assert_eq!(
            asked(PlayerAction::Previous, NOW),
            std::slice::from_ref(&start)
        );
        let early = Now {
            position: 3.0,
            ..NOW
        };
        assert_eq!(asked(PlayerAction::Previous, early), [Request::Previous]);
        let first = Now {
            has_previous: false,
            ..early
        };
        assert_eq!(
            asked(PlayerAction::Previous, first),
            std::slice::from_ref(&start)
        );
        let ended = Now { ended: true, ..NOW };
        for (action, now) in [
            (PlayerAction::TogglePlay, ended),
            (PlayerAction::Restart, NOW),
        ] {
            assert_eq!(asked(action.clone(), now), std::slice::from_ref(&start));
            let paused = Now {
                paused: true,
                ..now
            };
            assert_eq!(asked(action, paused), [start.clone(), Request::Play]);
        }
    }

    #[test]
    fn a_held_key_sends_the_first_and_the_last_jump_of_every_pause() {
        let mut jumps = Jumps::default();
        assert_eq!(jumps.ask(10.0), Some(10.0));
        assert_eq!(jumps.ask(20.0), None);
        assert_eq!(jumps.ask(30.0), None);
        assert_eq!(jumps.rested(), Some(30.0));
        assert_eq!(jumps.ask(40.0), None);
        assert_eq!(jumps.rested(), Some(40.0));
        assert_eq!(jumps.rested(), None);
        assert_eq!(jumps.ask(50.0), Some(50.0));
    }

    #[test]
    fn the_way_back_stays_open_while_the_group_goes_on() {
        let (jobs, _inbox) = std::sync::mpsc::channel();
        let mut company = Company::new(Remote::new(jobs, 0));
        assert!(!company.can_follow());
        for episode in ["first", "second"] {
            company.status = Status {
                group: Some(Group {
                    id: "group".into(),
                    name: "Group".into(),
                    participants: Vec::new(),
                }),
                item_id: Some(episode.into()),
                following: false,
                ..Status::default()
            };
            assert!(company.can_follow());
            assert_eq!(company.plays(), None);
        }
        company.status.following = true;
        assert!(!company.can_follow());
    }

    #[test]
    fn the_speed_is_off_in_a_group() {
        assert_eq!(requests(&PlayerAction::Speed(1.5), NOW), Some(Vec::new()));
        assert_eq!(requests(&PlayerAction::Faster(1), NOW), Some(Vec::new()));
    }

    #[test]
    fn volume_tracks_and_picture_stay_personal() {
        for action in [
            PlayerAction::ToggleMute,
            PlayerAction::Louder(0.1),
            PlayerAction::Audio(1),
            PlayerAction::Subtitles(None),
            PlayerAction::Quality(None),
            PlayerAction::Leave,
            PlayerAction::Fullscreen,
            // Becomes a jump to a place, see `App::seek`.
            PlayerAction::Skip(10.0),
        ] {
            assert_eq!(requests(&action, NOW), None);
        }
    }

    #[test]
    fn somebody_with_two_devices_is_named_once() {
        let names = ["Mia", "Ben", "Mia"].map(str::to_owned);
        assert_eq!(people(&names), [("Ben", 1), ("Mia", 2)]);
    }

    #[test]
    fn ids_are_the_same_with_and_without_dashes() {
        let plain = "0f2b0c7a5d8e4c3b9a1f6e5d4c3b2a19";
        assert!(same_id(plain, "0F2B0C7A-5D8E-4C3B-9A1F-6E5D4C3B2A19"));
        assert!(!same_id(plain, "1f2b0c7a5d8e4c3b9a1f6e5d4c3b2a19"));
    }
}
