//! Several apps, a server and their players in simulated time.

use std::collections::VecDeque;
use std::sync::Arc;

use maggi_jellyfin::time::TICKS_PER_SECOND;
use maggi_jellyfin::{Error, SyncPlayCall, SyncPlayGroup};
use serde_json::Value;

use super::film::{Behaviour, TestFilm};
use super::server::{State, TestServer};
use crate::clock::Sample;
use crate::group::{Goal, Input, Job, Membership, Output};
use crate::message;
use crate::{Event, FilmStatus, GroupState, Problem, Request};

const STEP: f64 = 0.005;
/// One way between an app and the server.
const WAY: f64 = 0.015;
/// The clocks of the computers are wrong by this much per app.
const WRONG: i64 = 1234 * TICKS_PER_SECOND;
const START: i64 = 1_800_000_000 * TICKS_PER_SECOND;

struct App {
    group: Membership,
    film: Option<(String, TestFilm, FilmStatus)>,
    how: Behaviour,
    /// Until it has opened what it was asked to.
    open_time: f64,
    opening: VecDeque<(f64, String, f64)>,
    events: Vec<Event>,
    /// Deliveries to the server and back, in order.
    outgoing: VecDeque<(f64, Job)>,
    incoming: VecDeque<(f64, Input)>,
    wake: i64,
    online: bool,
    over: Option<Problem>,
}

struct Simulation {
    now: f64,
    server: TestServer,
    apps: Vec<App>,
}

fn at(now: f64) -> i64 {
    (now * TICKS_PER_SECOND as f64) as i64
}

impl Simulation {
    fn new() -> Self {
        Self {
            now: 0.0,
            server: TestServer::new(),
            apps: Vec::new(),
        }
    }

    /// Adds an app that creates the group, or joins it if there is one. `film` is open before.
    fn enter(&mut self, film: Option<(&str, f64)>, how: Behaviour) -> usize {
        let goal = if self.server.exists {
            Goal::Join(super::server::GROUP.into())
        } else {
            Goal::Create("Film night".into())
        };
        let index = self.apps.len();
        self.apps.push(App {
            group: Membership::new(goal, &format!("user{index}"), 0),
            film: None,
            how,
            open_time: 0.1,
            opening: VecDeque::new(),
            events: Vec::new(),
            outgoing: VecDeque::new(),
            incoming: VecDeque::new(),
            wake: 0,
            online: true,
            over: None,
        });
        if let Some((item, start)) = film {
            self.user_opens(index, item, start);
            self.run(1.5);
        }
        self.measure(index, 0.0);
        self.input(index, Input::Connected);
        self.run(0.0);
        index
    }

    /// The local clock of an app.
    fn local(&self, app: usize) -> i64 {
        at(self.now) + WRONG * app as i64
    }

    fn server_time(&self) -> i64 {
        START + at(self.now)
    }

    fn measure(&mut self, app: usize, error: f64) {
        let local = self.local(app);
        let server = self.server_time();
        let sample = Sample {
            asked: local - at(WAY + error),
            received: server,
            answered: server,
            arrived: local + at(WAY),
        };
        self.input(app, Input::Clock(sample));
    }

    fn user_opens(&mut self, app: usize, item: &str, start: f64) {
        let film = TestFilm::new(self.now, start, self.apps[app].how.clone());
        self.apps[app].film = Some((item.into(), film.clone(), FilmStatus::Loading));
        let film = Arc::new(film);
        self.input(
            app,
            Input::Attach {
                item: item.into(),
                film,
            },
        );
    }

    fn user_closes(&mut self, app: usize) {
        self.apps[app].film = None;
        self.input(app, Input::Detach);
    }

    fn request(&mut self, app: usize, request: Request) {
        self.input(app, Input::Request(request));
    }

    fn input(&mut self, app: usize, input: Input) {
        let local = self.local(app);
        let output = self.apps[app].group.handle(local, input);
        self.apply(app, output);
    }

    fn apply(&mut self, index: usize, output: Vec<Output>) {
        let (now, local) = (self.now, self.local(index));
        let app = &mut self.apps[index];
        app.wake = app.group.wake(local).at;
        for output in output {
            match output {
                Output::Job(job) => app.outgoing.push_back((now + WAY, job)),
                Output::Event(event) => {
                    match &event {
                        Event::Open {
                            item_id,
                            start_seconds,
                        } => app.opening.push_back((
                            now + app.open_time,
                            item_id.clone(),
                            *start_seconds,
                        )),
                        Event::Stop => app.film = None,
                        _ => {}
                    }
                    app.events.push(event);
                }
                Output::Entered => {}
                Output::Over(problem) => app.over = Some(problem),
            }
        }
    }

    fn run(&mut self, seconds: f64) {
        let end = self.now + seconds;
        loop {
            for app in 0..self.apps.len() {
                self.step(app);
            }
            if self.now >= end {
                return;
            }
            self.now += STEP;
        }
    }

    fn step(&mut self, index: usize) {
        let now = self.now;
        if let Some((_, film, known)) = &mut self.apps[index].film {
            film.advance(now);
            let status = film.status();
            if std::mem::replace(known, status) != status {
                self.input(index, Input::Film(status));
            }
        }
        if self.apps[index]
            .opening
            .front()
            .is_some_and(|open| open.0 <= now)
            && let Some((_, item, start)) = self.apps[index].opening.pop_front()
        {
            self.user_opens(index, &item, start);
        }
        while self.apps[index]
            .outgoing
            .front()
            .is_some_and(|sent| sent.0 <= now)
        {
            if let Some((_, job)) = self.apps[index].outgoing.pop_front() {
                self.serve(index, job);
            }
        }
        while self.apps[index]
            .incoming
            .front()
            .is_some_and(|sent| sent.0 <= now)
        {
            if let Some((_, input)) = self.apps[index].incoming.pop_front() {
                self.input(index, input);
            }
        }
        let local = self.local(index);
        if self.apps[index].wake <= local {
            let output = self.apps[index].group.tick(local);
            self.apply(index, output);
        }
    }

    fn serve(&mut self, from: usize, mut job: Job) {
        if !self.apps[from].online {
            let error = Error::Unreachable("offline".into());
            self.reply(from, Input::Done(job, Err(error)));
            return;
        }
        let time = self.server_time();
        let known = match &mut job {
            Job::Call { call, .. } => self.server.call(time, from, call),
            Job::Open { item, start, alone } => {
                // Films are called "film", episodes "e1" to "e3".
                let items = match item
                    .strip_prefix('e')
                    .filter(|_| !*alone)
                    .and_then(|n| n.parse::<u32>().ok())
                {
                    Some(first) => (first..=3).map(|n| format!("e{n}")).collect(),
                    None => vec![item.clone()],
                };
                *alone = items.len() == 1;
                let call = SyncPlayCall::Queue {
                    items,
                    start: *start,
                };
                self.server.call(time, from, &call)
            }
            Job::Look => {
                let groups = self.groups();
                self.reply(from, Input::Groups(groups));
                return;
            }
        };
        for (session, text) in self.server.take() {
            if let Some(message) = message::parse(&text).filter(|_| self.apps[session].online) {
                self.reply(session, Input::Message(message));
            }
        }
        let result = if known { Ok(()) } else { Err(Error::Forbidden) };
        self.reply(from, Input::Done(job, result));
    }

    fn groups(&self) -> Vec<SyncPlayGroup> {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let groups = self.server.groups();
        let groups = groups.as_array().unwrap().iter();
        groups
            .map(|group| SyncPlayGroup {
                id: text(&group["GroupId"]),
                name: text(&group["GroupName"]),
                state: text(&group["State"]),
                participants: group["Participants"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(text)
                    .collect(),
            })
            .collect()
    }

    fn reply(&mut self, to: usize, input: Input) {
        let at = self.now + WAY;
        self.apps[to].incoming.push_back((at, input));
    }

    fn film(&self, app: usize) -> &TestFilm {
        &self.apps[app].film.as_ref().expect("no film").1
    }

    fn item(&self, app: usize) -> Option<&str> {
        self.apps[app].film.as_ref().map(|film| film.0.as_str())
    }

    /// All of them play the same title at the same position.
    #[track_caller]
    fn assert_in_step(&self, apps: &[usize]) {
        for app in apps {
            let (film, other) = (self.film(*app), self.film(apps[0]));
            assert_eq!(film.status(), FilmStatus::Playing, "app {app}");
            assert_eq!(self.item(*app), self.server.title(), "app {app}");
            let apart = (film.at() - other.at()).abs();
            assert!(apart < 0.08, "app {app} is {apart} away at {}", film.at());
            let status = self.apps[*app].group.status();
            assert_eq!(status.state, GroupState::Playing);
            assert!(status.following && status.connected);
        }
    }

    #[track_caller]
    fn assert_paused(&self, apps: &[usize], position: f64) {
        for app in apps {
            let film = self.film(*app);
            assert_eq!(film.status(), FilmStatus::Paused, "app {app}");
            let apart = (film.at() - position).abs();
            assert!(apart < 0.1, "app {app} is {apart} away at {}", film.at());
            assert_eq!(film.rate(), 1.0);
            assert_eq!(self.apps[*app].group.status().state, GroupState::Paused);
        }
    }

    fn readies(&self, app: usize) -> usize {
        self.server
            .count(app, |call| matches!(call, SyncPlayCall::Ready(_)))
    }

    fn stalls(&self, app: usize) -> usize {
        self.server
            .count(app, |call| matches!(call, SyncPlayCall::Buffering(_)))
    }

    fn opened(&self, app: usize) -> usize {
        let events = self.apps[app].events.iter();
        events
            .filter(|event| matches!(event, Event::Open { .. }))
            .count()
    }
}

/// Two apps that watch the same title for a while.
fn two(item: &str) -> Simulation {
    let mut sim = Simulation::new();
    sim.enter(Some((item, 600.0)), Behaviour::default());
    sim.run(3.0);
    sim.enter(None, Behaviour::default());
    sim.run(8.0);
    sim.assert_in_step(&[0, 1]);
    sim
}

#[test]
fn the_film_of_the_creator_becomes_the_title() {
    let mut sim = Simulation::new();
    sim.enter(Some(("film", 600.0)), Behaviour::default());
    sim.run(3.0);
    sim.assert_in_step(&[0]);
    let position = sim.film(0).at();
    assert!((602.0..604.5).contains(&position), "{position}");
    // Not loaded again.
    assert_eq!(sim.opened(0), 0);

    sim.enter(
        None,
        Behaviour {
            load_time: 4.0,
            ..Behaviour::default()
        },
    );
    sim.run(3.0);
    assert_eq!(sim.film(0).status(), FilmStatus::Paused);
    assert_eq!(sim.apps[0].group.status().state, GroupState::Waiting);
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);
    assert_eq!(
        sim.apps[0].group.status().group.unwrap().participants,
        ["user0", "user1"]
    );
    assert_eq!((sim.readies(0), sim.readies(1)), (1, 1));
    assert_eq!((sim.stalls(0), sim.stalls(1)), (0, 0));
}

#[test]
fn whoever_joins_leaves_the_own_film_for_that_of_the_group() {
    let mut sim = Simulation::new();
    sim.enter(Some(("film", 600.0)), Behaviour::default());
    sim.run(3.0);
    sim.enter(Some(("other", 50.0)), Behaviour::default());
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);
    assert_eq!(sim.server.title(), Some("film"));

    // The same film is not loaded again.
    sim.enter(Some(("film", 0.0)), Behaviour::default());
    sim.run(6.0);
    sim.assert_in_step(&[0, 1, 2]);
    assert_eq!(sim.opened(2), 0);
}

#[test]
fn a_paused_film_stays_paused() {
    let mut sim = Simulation::new();
    let paused = Behaviour {
        starts_paused: true,
        ..Behaviour::default()
    };
    sim.enter(Some(("film", 600.0)), paused);
    sim.run(6.0);
    sim.assert_paused(&[0], 600.0);
    sim.enter(None, Behaviour::default());
    sim.run(6.0);
    sim.assert_paused(&[0, 1], 600.0);
    sim.request(1, Request::Play);
    sim.run(4.0);
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn a_group_without_a_title_takes_the_film_of_who_joins() {
    let mut sim = Simulation::new();
    sim.enter(None, Behaviour::default());
    sim.run(2.0);
    assert_eq!(sim.apps[0].group.status().state, GroupState::Idle);
    assert!(sim.apps[0].events.is_empty());
    sim.enter(Some(("film", 5.0)), Behaviour::default());
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn pausing_jumping_and_playing_apply_to_all() {
    let mut sim = two("film");
    sim.request(1, Request::Pause);
    sim.run(2.0);
    let position = sim.film(1).at();
    sim.assert_paused(&[0, 1], position);

    sim.request(0, Request::Seek { seconds: 1500.0 });
    sim.run(3.0);
    sim.assert_paused(&[0, 1], 1500.0);

    sim.request(0, Request::Play);
    sim.run(3.0);
    sim.assert_in_step(&[0, 1]);
    sim.request(1, Request::Seek { seconds: 20.0 });
    sim.run(5.0);
    sim.assert_in_step(&[0, 1]);
    assert!(sim.film(0).at() < 30.0);
    // One for the title, one per jump.
    assert!(sim.readies(0) <= 4, "{}", sim.readies(0));
    assert_eq!((sim.stalls(0), sim.stalls(1)), (0, 0));
}

#[test]
fn many_jumps_in_a_row_end_at_the_last_one() {
    let mut sim = two("film");
    for n in 1..=8 {
        sim.request(
            n % 2,
            Request::Seek {
                seconds: 100.0 * n as f64,
            },
        );
        sim.run(0.12);
    }
    sim.run(5.0);
    sim.assert_in_step(&[0, 1]);
    assert!(
        (800.0..806.0).contains(&sim.film(0).at()),
        "{}",
        sim.film(0).at()
    );
}

#[test]
fn everybody_waits_for_a_real_stall_only() {
    let mut sim = two("film");
    sim.film(1).stall(0.4);
    sim.run(4.0);
    assert_eq!(sim.stalls(1), 0);

    sim.film(1).stall(3.0);
    sim.run(2.0);
    assert_eq!(sim.stalls(1), 1);
    assert_eq!(sim.film(0).status(), FilmStatus::Paused);
    assert_eq!(sim.apps[0].group.status().state, GroupState::Waiting);
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);
    assert_eq!((sim.stalls(0), sim.stalls(1)), (0, 1));
}

#[test]
fn somebody_can_start_without_the_others() {
    let mut sim = two("film");
    sim.film(1).stall(8.0);
    sim.run(2.0);
    assert_eq!(sim.film(0).status(), FilmStatus::Paused);
    sim.request(0, Request::Play);
    sim.run(2.0);
    assert_eq!(sim.film(0).status(), FilmStatus::Playing);
    sim.run(20.0);
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn starting_without_somebody_who_loads() {
    let mut sim = two("film");
    sim.apps[1].how.load_time = 9.0;
    sim.request(
        0,
        Request::Open {
            item_id: "other".into(),
            start_seconds: 10.0,
        },
    );
    sim.run(4.0);
    sim.request(0, Request::Play);
    sim.run(2.0);
    assert_eq!(sim.film(0).status(), FilmStatus::Playing);
    sim.run(12.0);
    sim.assert_in_step(&[0, 1]);
    assert!(sim.film(0).at() > 20.0);
}

#[test]
fn the_next_episode_starts_once_for_all() {
    let mut sim = Simulation::new();
    let short = Behaviour {
        length: 20.0,
        ..Behaviour::default()
    };
    sim.enter(Some(("e1", 5.0)), short.clone());
    sim.enter(None, short);
    sim.run(5.0);
    sim.assert_in_step(&[0, 1]);
    let status = sim.apps[1].group.status();
    assert!(status.has_next && !status.has_previous);
    sim.run(15.0);
    assert_eq!(sim.server.title(), Some("e2"));
    sim.assert_in_step(&[0, 1]);
    assert_eq!((sim.opened(0), sim.opened(1)), (1, 2));

    sim.request(1, Request::Next);
    sim.run(5.0);
    assert_eq!(sim.server.title(), Some("e3"));
    sim.assert_in_step(&[0, 1]);
    // Nothing follows the last one.
    sim.request(0, Request::Next);
    sim.run(30.0);
    assert_eq!(sim.film(0).status(), FilmStatus::Ended);
    assert_eq!(sim.server.title(), Some("e3"));
    sim.request(0, Request::Seek { seconds: 3.0 });
    sim.run(5.0);
    sim.assert_in_step(&[0, 1]);
    sim.request(0, Request::Previous);
    sim.run(5.0);
    assert_eq!(sim.server.title(), Some("e2"));
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn a_film_opened_by_hand_is_for_everybody() {
    let mut sim = two("film");
    sim.user_opens(1, "other", 300.0);
    sim.run(7.0);
    assert_eq!(sim.server.title(), Some("other"));
    sim.assert_in_step(&[0, 1]);
    assert_eq!(sim.opened(1), 1, "its own film was loaded again");
    assert!((300.0..307.0).contains(&sim.film(0).at()));
}

/// One app asks first and opens the film when it is told to, the other opens it at once.
#[test]
fn asking_for_a_film_and_opening_it_work_in_any_order() {
    let other = || Request::Open {
        item_id: "other".into(),
        start_seconds: 300.0,
    };
    for attached_first in [true, false] {
        for wait in [0.0, 0.01, 0.05, 0.5] {
            let mut sim = two("film");
            if attached_first {
                sim.user_opens(1, "other", 300.0);
                sim.run(wait);
                sim.request(1, other());
            } else {
                sim.request(1, other());
                sim.run(wait);
                sim.user_opens(1, "other", 300.0);
            }
            sim.run(8.0);
            sim.assert_in_step(&[0, 1]);
            let position = sim.film(0).at();
            assert!((300.0..309.0).contains(&position), "{position}");
            assert!(sim.opened(0) <= 1, "{}", sim.opened(0));
        }
    }
}

#[test]
fn two_films_opened_at_the_same_time_become_one() {
    for wait in [0.0, 0.01, 0.05, 0.3, 0.9, 1.0] {
        let mut sim = two("film");
        sim.user_opens(0, "left", 10.0);
        sim.run(wait);
        sim.user_opens(1, "right", 20.0);
        sim.run(12.0);
        sim.assert_in_step(&[0, 1]);
    }
}

#[test]
fn a_new_title_while_the_old_one_still_loads() {
    for (wait, open_time) in [(0.05, 0.1), (0.3, 0.6), (0.5, 0.1), (0.2, 1.0)] {
        let mut sim = two("film");
        sim.apps[1].open_time = open_time;
        for item in ["left", "right", "left", "last"] {
            sim.request(
                0,
                Request::Open {
                    item_id: item.into(),
                    start_seconds: 0.0,
                },
            );
            sim.run(wait);
        }
        sim.run(12.0);
        assert_eq!(sim.server.title(), Some("last"), "{wait}");
        sim.assert_in_step(&[0, 1]);
    }
}

#[test]
fn titles_the_app_has_left_out_do_not_block_it() {
    let mut sim = two("film");
    for item in ["left", "right", "left"] {
        sim.request(
            0,
            Request::Open {
                item_id: item.into(),
                start_seconds: 0.0,
            },
        );
    }
    sim.run(0.08);
    // Only the last one is opened.
    sim.apps[1].opening.drain(..2);
    sim.run(10.0);
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn closing_the_player_does_not_stop_the_others() {
    let mut sim = two("e1");
    sim.user_closes(1);
    sim.run(3.0);
    sim.assert_in_step(&[0]);
    let status = sim.apps[1].group.status();
    assert!(!status.following && status.group.is_some());
    sim.request(0, Request::Seek { seconds: 60.0 });
    sim.run(4.0);
    sim.assert_in_step(&[0]);
    assert_eq!(sim.opened(1), 1);

    sim.request(1, Request::Follow);
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);

    // It counts again: the other one waits for it.
    sim.film(1).stall(3.0);
    sim.run(1.5);
    assert_eq!(sim.film(0).status(), FilmStatus::Paused);
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn closing_it_while_the_others_wait_lets_them_go_on() {
    let mut sim = two("film");
    sim.film(1).stall(60.0);
    sim.run(2.0);
    assert_eq!(sim.film(0).status(), FilmStatus::Paused);
    sim.user_closes(1);
    sim.run(2.0);
    sim.assert_in_step(&[0]);
}

#[test]
fn a_broken_film_does_not_stop_the_others() {
    let mut sim = two("film");
    sim.film(1).fail();
    sim.run(3.0);
    sim.assert_in_step(&[0]);
    assert!(!sim.apps[1].group.status().following);
    sim.request(1, Request::Follow);
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn another_audio_track_loads_the_film_again() {
    for (load_time, stalls) in [(0.3, 0), (2.5, 1)] {
        let mut sim = two("film");
        sim.film(1).reload(load_time);
        sim.run(8.0);
        sim.assert_in_step(&[0, 1]);
        assert_eq!(sim.stalls(1), stalls);

        sim.request(0, Request::Pause);
        sim.run(2.0);
        let position = sim.film(0).at();
        sim.film(1).reload(load_time);
        sim.run(6.0);
        sim.assert_paused(&[0, 1], position);

        // With a new player.
        sim.user_opens(1, "film", position);
        sim.run(5.0);
        sim.assert_paused(&[0, 1], position);
        assert_eq!(sim.opened(1), 1);
    }
}

#[test]
fn a_film_that_cannot_jump_exactly_does_not_loop() {
    for seek_error in [0.4, 0.8, -3.0] {
        let mut sim = Simulation::new();
        sim.enter(Some(("film", 600.0)), Behaviour::default());
        sim.enter(
            None,
            Behaviour {
                seek_error,
                ..Behaviour::default()
            },
        );
        sim.run(20.0);
        sim.request(0, Request::Seek { seconds: 900.0 });
        sim.run(30.0);
        assert_eq!(sim.film(0).status(), FilmStatus::Playing, "{seek_error}");
        assert_eq!(sim.film(1).status(), FilmStatus::Playing, "{seek_error}");
        assert!(sim.readies(1) <= 8, "{seek_error}: {}", sim.readies(1));
        assert!(
            sim.film(1).seeks() < 40,
            "{seek_error}: {}",
            sim.film(1).seeks()
        );
    }
}

#[test]
fn a_title_of_unknown_length_plays_as_well() {
    let mut sim = Simulation::new();
    sim.server.no_length = true;
    sim.enter(Some(("film", 600.0)), Behaviour::default());
    sim.run(10.0);
    sim.assert_in_step(&[0]);
    assert!(sim.readies(0) < 6);
}

#[test]
fn slow_films_and_late_starts_are_caught_up() {
    let mut sim = Simulation::new();
    sim.enter(Some(("film", 600.0)), Behaviour::default());
    let slow = Behaviour {
        latency: 0.25,
        seek_time: 0.5,
        speed: 0.998,
        ..Behaviour::default()
    };
    sim.enter(None, slow);
    sim.run(20.0);
    let speeds = |sim: &mut Simulation| {
        for _ in 0..100 {
            sim.run(0.2);
            sim.assert_in_step(&[0, 1]);
            assert!((0.95..=1.05).contains(&sim.film(1).rate()));
        }
    };
    speeds(&mut sim);
    sim.request(0, Request::Seek { seconds: 5.0 });
    sim.run(20.0);
    speeds(&mut sim);
}

#[test]
fn bad_measurements_of_the_clock_do_no_harm() {
    let mut sim = two("film");
    for error in [0.5, 0.9, 0.3] {
        sim.measure(1, error);
        sim.run(3.0);
        sim.assert_in_step(&[0, 1]);
    }
}

#[test]
fn comes_back_after_the_connection_was_lost() {
    let mut sim = two("film");
    sim.apps[1].online = false;
    sim.input(1, Input::Disconnected(Error::Unreachable("gone".into())));
    sim.server.leave(1);
    sim.run(5.0);
    let status = sim.apps[1].group.status();
    assert!(!status.connected && status.group.is_some());
    // The film goes on in the meantime.
    assert_eq!(sim.film(1).status(), FilmStatus::Playing);
    sim.request(1, Request::Next);
    let last = sim.apps[1].events.last();
    assert_eq!(
        last,
        Some(&Event::Problem {
            problem: Problem::Connection
        })
    );

    sim.apps[1].online = true;
    sim.input(1, Input::Connected);
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);
    assert_eq!(sim.opened(1), 1);

    // Who was not watching before is not asked to.
    sim.user_closes(1);
    sim.run(1.0);
    sim.input(1, Input::Disconnected(Error::Unreachable("gone".into())));
    sim.server.leave(1);
    sim.input(1, Input::Connected);
    sim.run(4.0);
    sim.assert_in_step(&[0]);
    assert_eq!(sim.opened(1), 1);
}

#[test]
fn a_server_that_forgot_the_app_gets_to_know_it_again() {
    let mut sim = two("film");
    sim.server.leave(1);
    sim.request(1, Request::Play);
    sim.run(6.0);
    assert!(sim.apps[1].group.status().connected);
    assert_eq!(sim.server.members(), 2);
}

#[test]
fn a_group_that_is_gone_is_reported() {
    let mut sim = two("film");
    sim.input(1, Input::Disconnected(Error::Unreachable("gone".into())));
    sim.server.leave(1);
    sim.server.leave(0);
    sim.input(1, Input::Connected);
    sim.run(1.0);
    assert_eq!(sim.apps[1].over, Some(Problem::GroupGone));

    // Nobody else was there, so a new one is as good.
    let mut sim = Simulation::new();
    sim.enter(Some(("film", 600.0)), Behaviour::default());
    sim.run(3.0);
    sim.input(0, Input::Disconnected(Error::Unreachable("gone".into())));
    sim.server.leave(0);
    sim.run(3.0);
    sim.input(0, Input::Connected);
    sim.run(5.0);
    sim.assert_in_step(&[0]);
    assert_eq!(sim.opened(0), 0);
    assert!(sim.film(0).at() > 606.0, "{}", sim.film(0).at());
}

#[test]
fn without_a_connection_the_own_film_can_still_be_paused() {
    let mut sim = two("film");
    sim.input(1, Input::Disconnected(Error::Unreachable("gone".into())));
    sim.server.leave(1);
    sim.request(1, Request::Pause);
    sim.run(3.0);
    assert_eq!(sim.film(1).status(), FilmStatus::Paused);
    sim.request(1, Request::Seek { seconds: 50.0 });
    sim.run(2.0);
    assert_eq!(
        (sim.film(1).status(), sim.film(1).at()),
        (FilmStatus::Paused, 50.0)
    );
    sim.request(1, Request::Play);
    sim.run(2.0);
    assert_eq!(sim.film(1).status(), FilmStatus::Playing);
    sim.request(1, Request::Pause);
    sim.run(2.0);
    sim.assert_in_step(&[0]);
    // The group wins.
    sim.input(1, Input::Connected);
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);
    assert!(sim.film(0).at() > 600.0);
}

#[test]
fn a_group_that_waits_for_nobody_is_put_right() {
    let late = SyncPlayCall::Next("entry0".into());
    let mut sim = two("film");
    let time = sim.server_time();
    sim.server.call(time, 0, &late);
    assert_eq!(sim.server.state, State::Waiting);
    sim.run(30.0);
    assert_eq!(sim.server.state, State::Playing);
    sim.assert_in_step(&[0, 1]);
    assert!(sim.film(0).at() > 630.0, "{}", sim.film(0).at());

    let time = sim.server_time();
    sim.server.call(time, 0, &late);
    let position = sim.film(0).at();
    sim.request(1, Request::Pause);
    sim.run(4.0);
    sim.assert_paused(&[0, 1], position);
}

#[test]
fn a_title_somebody_may_not_see_is_reported() {
    let mut sim = two("film");
    sim.server.hidden = Some("secret".into());
    sim.user_opens(1, "secret", 0.0);
    sim.run(10.0);
    let problem = Event::Problem {
        problem: Problem::NoLibraryAccess,
    };
    assert!(sim.apps[1].events.contains(&problem));
    // It watches the film alone, the other one is not disturbed.
    assert_eq!(sim.film(1).status(), FilmStatus::Playing);
    assert!(!sim.apps[1].group.status().following);
    sim.assert_in_step(&[0]);
}

#[test]
fn the_film_goes_on_alone_after_leaving() {
    let mut sim = two("film");
    sim.film(0).stall(5.0);
    sim.run(2.0);
    assert_eq!(sim.film(1).status(), FilmStatus::Paused);
    sim.apps[1].group.release();
    sim.film(1).advance(sim.now + 0.1);
    assert_eq!(sim.film(1).status(), FilmStatus::Playing);

    let mut sim = two("film");
    sim.request(0, Request::Pause);
    sim.run(2.0);
    sim.apps[1].group.release();
    sim.film(1).advance(sim.now + 0.1);
    assert_eq!(sim.film(1).status(), FilmStatus::Paused);
}

#[test]
fn the_server_state_is_the_one_shown() {
    let mut sim = two("film");
    sim.request(0, Request::Pause);
    sim.run(1.0);
    assert_eq!(sim.server.state, State::Paused);
    assert_eq!(sim.apps[1].group.status().state, GroupState::Paused);
}

impl Simulation {
    /// The connection of an app breaks and the server notices.
    fn cut(&mut self, app: usize) {
        self.apps[app].online = false;
        self.input(app, Input::Disconnected(Error::Unreachable("gone".into())));
        self.server.leave(app);
    }

    fn connect(&mut self, app: usize) {
        self.apps[app].online = true;
        self.input(app, Input::Connected);
    }

    fn open_for_all(&mut self, app: usize, item: &str, start_seconds: f64) {
        let item_id = item.into();
        self.request(
            app,
            Request::Open {
                item_id,
                start_seconds,
            },
        );
    }

    fn problems(&self, app: usize) -> usize {
        let events = self.apps[app].events.iter();
        events
            .filter(|event| matches!(event, Event::Problem { .. }))
            .count()
    }

    fn status(&self, app: usize) -> crate::Status {
        self.apps[app].group.status()
    }

    /// Sends a call past the app, as another app would.
    fn call(&mut self, from: usize, call: &SyncPlayCall) {
        let time = self.server_time();
        self.server.call(time, from, call);
        for (session, text) in self.server.take() {
            if let Some(message) = message::parse(&text) {
                self.reply(session, Input::Message(message));
            }
        }
    }
}

/// App 1 watches a title alone that app 0 may not see.
fn one_alone() -> Simulation {
    let mut sim = two("film");
    sim.server.hidden = Some("secret".into());
    sim.user_opens(1, "secret", 0.0);
    sim.run(15.0);
    assert!(!sim.status(1).following);
    sim
}

#[test]
fn giving_up_while_a_title_is_opened() {
    for how in ["close", "fail", "fail without a film"] {
        let mut sim = two("film");
        sim.apps[1].open_time = 1000.0;
        sim.open_for_all(0, "other", 0.0);
        sim.run(1.0);
        sim.apps[1].opening.clear();
        sim.apps[1].open_time = 0.1;
        match how {
            "close" => sim.user_closes(1),
            "fail" => sim.film(1).fail(),
            _ => {
                sim.apps[1].film = None;
                sim.input(1, Input::Film(FilmStatus::Failed));
            }
        }
        sim.run(2.0);
        assert!(!sim.status(1).following, "{how}");
        sim.assert_in_step(&[0]);
        sim.request(1, Request::Follow);
        sim.run(6.0);
        sim.assert_in_step(&[0, 1]);
    }
}

#[test]
fn an_app_that_closes_the_old_film_first_still_opens_the_next() {
    for late in [false, true] {
        let mut sim = two("e1");
        sim.apps[1].open_time = 1000.0;
        sim.request(0, Request::Next);
        sim.run(0.3);
        sim.user_closes(1);
        sim.run(0.5);
        sim.apps[1].opening.clear();
        sim.apps[1].open_time = 0.1;
        if late {
            // Opens a title that is not the current one any more. Nobody has chosen it.
            sim.request(0, Request::Next);
            sim.run(0.3);
        }
        sim.user_opens(1, "e2", 0.0);
        sim.run(8.0);
        assert_eq!(sim.server.title(), Some(if late { "e3" } else { "e2" }));
        sim.assert_in_step(&[0, 1]);
    }
}

#[test]
fn a_film_watched_alone_is_not_offered_again_by_loading_it_again() {
    let mut sim = one_alone();
    let problems = sim.problems(1);
    sim.server.hidden = None;
    sim.user_opens(1, "secret", 15.0);
    for _ in 0..50 {
        sim.run(0.1);
        assert_ne!(sim.film(1).status(), FilmStatus::Paused);
    }
    assert_eq!(sim.problems(1), problems);
    sim.assert_in_step(&[0]);
    assert_eq!(sim.server.title(), Some("film"));

    // After closing it, opening it is a new choice.
    sim.user_closes(1);
    sim.run(1.0);
    sim.user_opens(1, "secret", 30.0);
    sim.run(6.0);
    assert_eq!(sim.server.title(), Some("secret"));
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn the_end_of_the_group_film_does_not_close_another_one() {
    let stop = |sim: &mut Simulation| {
        let time = sim.server_time();
        let order = message::Order {
            kind: message::OrderKind::Stop,
            when: time,
            position: 0,
            playlist_item: String::new(),
            emitted: time,
        };
        let group = message::normal_id(super::server::GROUP);
        sim.input(1, Input::Message(message::Message::Order { group, order }));
        sim.apps[1].events.contains(&Event::Stop)
    };
    assert!(!stop(&mut one_alone()));
    assert!(stop(&mut two("film")));
}

#[test]
fn another_film_can_be_moved_without_a_connection() {
    let mut sim = two("film");
    sim.cut(1);
    sim.user_opens(1, "other", 0.0);
    sim.run(3.0);
    assert!(!sim.status(1).following);
    sim.request(1, Request::Pause);
    sim.run(1.0);
    assert_eq!(sim.film(1).status(), FilmStatus::Paused);
    sim.request(1, Request::Seek { seconds: 70.0 });
    sim.run(1.0);
    assert_eq!(sim.film(1).at(), 70.0);
    assert_eq!(sim.problems(1), 0);
    sim.connect(1);
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);
}

/// Both watch a film to its end.
fn two_at_the_end() -> Simulation {
    let mut sim = Simulation::new();
    let short = Behaviour {
        length: 20.0,
        ..Behaviour::default()
    };
    sim.enter(Some(("film", 8.0)), short.clone());
    sim.enter(None, short);
    sim.run(20.0);
    assert_eq!(sim.film(0).status(), FilmStatus::Ended);
    assert_eq!(sim.film(1).status(), FilmStatus::Ended);
    sim
}

#[test]
fn a_film_that_has_ended_starts_again_without_a_connection() {
    for request in [
        Request::Play,
        Request::Seek { seconds: 0.0 },
        Request::Follow,
    ] {
        let mut sim = two_at_the_end();
        sim.cut(1);
        sim.request(1, request);
        sim.run(3.0);
        assert_eq!(sim.film(1).status(), FilmStatus::Playing);
        assert!(
            (1.5..3.1).contains(&sim.film(1).at()),
            "{}",
            sim.film(1).at()
        );
        assert_eq!(sim.problems(1), 0);
    }
}

#[test]
fn a_film_that_has_ended_starts_again_for_all() {
    let seek = || Request::Seek { seconds: 0.0 };
    for requests in [
        vec![seek()],
        vec![seek(), Request::Play],
        vec![Request::Play],
        vec![Request::Play, Request::Play],
    ] {
        let mut sim = two_at_the_end();
        for app in &mut sim.apps {
            app.open_time = 2.0;
        }
        for request in requests {
            sim.request(0, request);
        }
        sim.run(1.5);
        // Nobody starts before the others are there.
        assert_eq!(sim.server.state, State::Waiting);
        sim.run(5.0);
        sim.assert_in_step(&[0, 1]);
        assert!(sim.film(0).at() < 6.0);
        assert!(sim.opened(1) <= 2);
    }
}

#[test]
fn playing_later_still_starts_without_the_others() {
    let mut sim = two("film");
    sim.request(0, Request::Seek { seconds: 50.0 });
    sim.run(0.15);
    sim.film(1).stall(30.0);
    sim.run(3.0);
    assert_eq!(sim.server.state, State::Waiting);
    sim.request(0, Request::Play);
    sim.run(1.5);
    assert_eq!(sim.film(0).status(), FilmStatus::Playing);
}

#[test]
fn pausing_while_the_group_waits_leads_to_a_pause() {
    let mut sim = two("film");
    sim.film(1).stall(4.0);
    sim.run(2.0);
    assert_eq!(sim.server.state, State::Waiting);
    sim.request(0, Request::Pause);
    sim.run(8.0);
    let position = sim.film(0).at();
    sim.assert_paused(&[0, 1], position);

    let mut sim = two("film");
    sim.request(0, Request::Seek { seconds: 50.0 });
    sim.request(0, Request::Pause);
    sim.run(5.0);
    sim.assert_paused(&[0, 1], 50.0);
    // Not dropped as the echo of a jump.
    sim.request(0, Request::Seek { seconds: 90.0 });
    sim.request(0, Request::Play);
    sim.run(5.0);
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn who_closed_the_player_is_not_called_back_by_the_next_episode() {
    let mut sim = two("e1");
    sim.user_closes(1);
    sim.run(1.0);
    sim.request(0, Request::Next);
    sim.run(5.0);
    sim.assert_in_step(&[0]);
    let status = sim.status(1);
    assert!(!status.following && status.item_id.as_deref() == Some("e2"));
    // Also not after a new connection.
    sim.cut(1);
    sim.request(0, Request::Previous);
    sim.run(1.0);
    sim.connect(1);
    sim.run(5.0);
    sim.assert_in_step(&[0]);
    assert_eq!(sim.opened(1), 1);

    sim.request(1, Request::Follow);
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);

    sim.user_closes(1);
    sim.run(1.0);
    sim.open_for_all(0, "film", 5.0);
    sim.run(6.0);
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn closing_the_player_after_the_end_is_no_decision() {
    let mut sim = Simulation::new();
    let short = Behaviour {
        length: 20.0,
        ..Behaviour::default()
    };
    sim.enter(Some(("e1", 8.0)), short.clone());
    sim.enter(None, short);
    sim.run(5.0);
    while sim.film(1).status() != FilmStatus::Ended {
        sim.run(0.005);
    }
    sim.run(0.01);
    sim.user_closes(1);
    sim.run(7.0);
    assert_eq!(sim.server.title(), Some("e2"));
    sim.assert_in_step(&[0, 1]);
}

#[test]
fn closing_the_player_without_a_connection_is_remembered() {
    let mut sim = two("film");
    sim.cut(1);
    sim.run(1.0);
    sim.user_closes(1);
    sim.run(2.0);
    sim.connect(1);
    sim.run(5.0);
    assert_eq!(sim.opened(1), 1);
    sim.assert_in_step(&[0]);
}

#[test]
fn not_waiting_is_said_again_until_the_server_knows_it() {
    let mut sim = two("film");
    sim.user_closes(1);
    sim.apps[1].outgoing.clear();
    let call = SyncPlayCall::IgnoreWait(true);
    let error = Error::Unexpected("status 500".into());
    sim.input(1, Input::Done(Job::Call { call, asked: false }, Err(error)));
    sim.run(1.0);
    sim.request(0, Request::Seek { seconds: 100.0 });
    sim.run(8.0);
    sim.assert_in_step(&[0]);
}

#[test]
fn leaving_a_paused_group_during_a_jump_leaves_the_film_paused() {
    let mut sim = two("film");
    sim.request(0, Request::Pause);
    sim.run(2.0);
    sim.request(0, Request::Seek { seconds: 1500.0 });
    while sim.film(1).status() == FilmStatus::Paused {
        sim.run(0.005);
    }
    sim.apps[1].group.release();
    sim.film(1).advance(sim.now + 0.1);
    assert_eq!(sim.film(1).status(), FilmStatus::Paused);
}

#[test]
fn a_connection_lost_while_creating_loses_no_film() {
    for online in [true, false] {
        for wait in [0.02, 0.035, 0.05, 0.06, 0.1, 0.5] {
            let mut sim = Simulation::new();
            sim.enter(Some(("film", 600.0)), Behaviour::default());
            sim.run(wait);
            sim.apps[0].online = online;
            sim.apps[0].incoming.clear();
            sim.cut(0);
            sim.run(1.0);
            // Once it is the title of the group, the film waits for the order to start.
            if sim.status(0).item_id.is_none() {
                assert_ne!(sim.film(0).status(), FilmStatus::Paused, "{wait}");
            }
            sim.connect(0);
            sim.run(15.0);
            if sim.apps[0].over.is_none() {
                sim.assert_in_step(&[0]);
            }
        }
    }
}

#[test]
fn a_ready_that_does_not_arrive_is_repeated_every_time() {
    let mut sim = two("film");
    for _ in 0..8 {
        sim.run(10.0);
        let before = sim.readies(0);
        let call = SyncPlayCall::Ready(maggi_jellyfin::SyncPlayMoment {
            when: 0,
            position: 0,
            playing: false,
            playlist_item: "x".into(),
        });
        let error = Error::Unexpected("status 500".into());
        sim.input(0, Input::Done(Job::Call { call, asked: false }, Err(error)));
        sim.run(5.0);
        assert_eq!(sim.readies(0), before + 1);
    }
}

#[test]
fn broken_numbers_do_no_harm() {
    for start in [i64::MAX, i64::MIN / 2, -1_000_000_000] {
        let mut sim = two("film");
        let items = vec!["other".into()];
        sim.call(0, &SyncPlayCall::Queue { items, start });
        sim.run(20.0);
        assert_eq!(sim.item(1), Some("other"));
    }
}

#[test]
fn a_later_episode_somebody_may_not_see_does_not_matter_yet() {
    let mut sim = two("film");
    sim.server.hidden = Some("e3".into());
    sim.user_opens(0, "e1", 0.0);
    sim.run(14.0);
    assert_eq!(sim.server.title(), Some("e1"));
    sim.assert_in_step(&[0, 1]);
    assert_eq!(sim.problems(0), 0);
}

fn joined(id: &str, name: &str) -> Input {
    let update = message::Update::Joined {
        name: name.into(),
        state: GroupState::Idle,
        participants: vec!["anna".into()],
    };
    let group = id.into();
    Input::Message(message::Message::Group { group, update })
}

#[test]
fn a_new_group_is_known_by_its_name() {
    let mut app = Membership::new(Goal::Create(" mine ".into()), "anna", 0);
    app.handle(0, Input::Connected);
    assert!(!app.handle(1, joined("old", "x")).contains(&Output::Entered));
    assert!(
        app.handle(2, joined("new", "mine"))
            .contains(&Output::Entered)
    );
}

/// Two devices of one user lose the connection, and with it their group.
#[test]
fn two_devices_of_one_user_find_each_other_again() {
    let calls = |out: Vec<Output>| -> Vec<SyncPlayCall> {
        let calls = out.into_iter().filter_map(|output| match output {
            Output::Job(Job::Call { call, .. }) => Some(call),
            _ => None,
        });
        calls.collect()
    };
    let lose = |goal: Goal| {
        let mut app = Membership::new(goal, "anna", 0);
        app.handle(0, Input::Connected);
        app.handle(1, joined("g1", "x"));
        app.handle(2, Input::Disconnected(Error::Unreachable("gone".into())));
        app.handle(3, Input::Connected);
        let gone = message::Message::Group {
            group: String::new(),
            update: message::Update::Gone,
        };
        let out = app.handle(4, Input::Message(gone));
        assert!(out.contains(&Output::Job(Job::Look)));
        app
    };
    let again = |user: &str| SyncPlayGroup {
        id: "g2".into(),
        name: "x".into(),
        state: "Idle".into(),
        participants: vec![user.into()],
    };
    let (create, join) = (|| Goal::Create("x".into()), || Goal::Join("g1".into()));

    let out = lose(create()).handle(5, Input::Groups(vec![again("ben")]));
    assert_eq!(calls(out), [SyncPlayCall::Create("x".into())]);
    for goal in [create(), join()] {
        let out = lose(goal).handle(5, Input::Groups(vec![again("anna")]));
        assert_eq!(calls(out), [SyncPlayCall::Join("g2".into())]);
    }
    let out = lose(join()).handle(5, Input::Groups(Vec::new()));
    assert!(out.contains(&Output::Over(Problem::GroupGone)));
}
