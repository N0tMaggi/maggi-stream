//! Two whole apps and the imitated server, with real threads, connections and time.

use std::thread;
use std::time::{Duration, Instant};

use maggi_jellyfin::SyncPlayCall;

use super::app::{App, apart};
use super::film::Behaviour;
use super::server::GROUP;
use super::wire::{Wire, client, until};
use crate::events::lock;
use crate::{Event, FilmStatus, GroupState, Problem, Request, Status, Together};

fn quick() -> Behaviour {
    Behaviour {
        load_time: 0.2,
        seek_time: 0.05,
        knows_start: false,
        ..Behaviour::default()
    }
}

fn app(wire: &Wire, session: usize) -> App {
    App::new(client(wire, session), quick())
}

/// Two apps that watch the same title.
fn two(wire: &Wire, item: &str) -> (App, App) {
    let (one, other) = (app(wire, 0), app(wire, 1));
    one.open(item, 600.0);
    until("loaded", || one.is(FilmStatus::Playing));
    one.together.create("Film night").unwrap();
    until("alone", || {
        one.together.status().state == GroupState::Playing
    });
    let groups = other.together.groups().unwrap();
    assert_eq!(groups[0].name, "Film night");
    other.together.join(&groups[0].id).unwrap();
    until("both play", || both_play(&one, &other));
    (one, other)
}

fn both_play(one: &App, other: &App) -> bool {
    [one, other].iter().all(|app| {
        app.is(FilmStatus::Playing) && app.together.status().state == GroupState::Playing
    })
}

/// Each app leaves up to 40 ms to the group alone while it plays, and 80 ms while it is paused.
/// On a busy computer two of them can stay apart by twice as much.
const PLAYING_APART: f64 = 0.085;
const PAUSED_APART: f64 = 0.165;

fn in_step(one: &App, other: &App) {
    until("both play", || both_play(one, other));
    closer(one, other, PLAYING_APART);
}

/// Says how far they were apart if it takes too long.
fn closer(one: &App, other: &App, limit: f64) {
    let started = Instant::now();
    loop {
        let apart = apart(one, other);
        if apart < limit {
            return;
        }
        let waited = started.elapsed();
        assert!(waited < Duration::from_secs(20), "still {apart} s apart");
    }
}

#[test]
fn a_whole_evening() {
    let wire = Wire::start();
    let (one, other) = two(&wire, "e1");
    in_step(&one, &other);
    assert_eq!(other.item().as_deref(), Some("e1"));
    let status = other.together.status();
    assert_eq!(status.group.unwrap().participants, ["user0", "user1"]);
    assert!(status.has_next && status.following && status.connected);

    other.together.request(Request::Pause);
    until("paused", || {
        one.is(FilmStatus::Paused) && other.is(FilmStatus::Paused)
    });
    closer(&one, &other, PAUSED_APART);

    one.together.request(Request::Seek { seconds: 1200.0 });
    one.together.request(Request::Play);
    until("plays there", || {
        both_play(&one, &other) && one.film().unwrap().at() > 1200.0
    });
    in_step(&one, &other);

    // The season has a special where it belongs in the story. The next season follows, the
    // one with all specials does not.
    let queue = lock(&wire.inner)
        .server
        .log
        .iter()
        .find_map(|(_, call)| match call {
            SyncPlayCall::Queue { items, .. } => Some(items.clone()),
            _ => None,
        });
    assert_eq!(queue.unwrap(), ["e1", "x1", "e2", "e3"]);

    one.together.detach();
    until("one is away", || !one.together.status().following);
    one.together.request(Request::Next);
    until("the next one there", || {
        other.item().as_deref() == Some("x1")
    });
    assert!(!one.together.status().following);
    one.together.request(Request::Follow);
    until("the next one", || one.item().as_deref() == Some("x1"));
    in_step(&one, &other);

    // Nobody hears about the own arrival.
    let arrivals = |app: &App| {
        let events = app.events().into_iter();
        let names = events.filter_map(|event| match event {
            Event::Joined { name } => Some(name),
            _ => None,
        });
        names.collect::<Vec<_>>()
    };
    assert_eq!(arrivals(&one), ["user1"]);
    assert!(arrivals(&other).is_empty());

    one.together.leave();
    assert_eq!(one.together.status(), Status::default());
    until("told", || {
        other.events().contains(&Event::Left {
            name: "user0".into(),
        })
    });
    until("closed", || lock(&wire.inner).alive == 1);
}

#[test]
fn the_token_is_only_in_the_header() {
    let wire = Wire::start();
    let one = app(&wire, 0);
    one.together.create("x").unwrap();
    let asked = lock(&wire.inner).sockets_asked.clone();
    assert_eq!(asked[0].0, "/jelly/socket");
    assert_eq!(asked[0].1, client(&wire, 0).authorization());
    assert!(asked[0].1.contains("token0"));
}

#[test]
fn redirects_are_not_followed() {
    let (wire, elsewhere) = (Wire::start(), Wire::start());
    lock(&wire.inner).how.redirect = Some(format!("{}/socket", elsewhere.address));
    let one = app(&wire, 0);
    assert_eq!(one.together.create("x"), Err(Problem::Connection));
    assert!(lock(&elsewhere.inner).sockets_asked.is_empty());
    assert_eq!(one.together.status(), Status::default());
}

#[test]
fn says_why_it_does_not_work() {
    let wire = Wire::start();
    let one = app(&wire, 0);
    assert_eq!(one.together.join("nowhere"), Err(Problem::GroupGone));
    lock(&wire.inner).how.refuse = Some(401);
    assert_eq!(one.together.create("x"), Err(Problem::NotAllowed));
    assert!(one.events().is_empty());
    one.together.set_client(None);
    assert_eq!(one.together.create("x"), Err(Problem::NotAllowed));
}

#[test]
fn connects_again_and_goes_on() {
    let wire = Wire::start();
    let (one, other) = two(&wire, "film");
    lock(&wire.inner).how.refuse = Some(503);
    wire.cut(1);
    until("noticed", || !other.together.status().connected);
    assert!(other.together.status().group.is_some());
    thread::sleep(Duration::from_millis(700));
    lock(&wire.inner).how.refuse = None;
    until("back", || other.together.status().connected);
    until("follows", || {
        other.together.status().state == GroupState::Playing
    });
    in_step(&one, &other);
}

#[test]
fn a_group_that_ended_meanwhile_is_reported() {
    let wire = Wire::start();
    let (one, other) = two(&wire, "film");
    lock(&wire.inner).how.refuse = Some(503);
    wire.cut(1);
    until("noticed", || !other.together.status().connected);
    one.together.leave();
    until("empty", || !lock(&wire.inner).server.exists);
    lock(&wire.inner).how.refuse = None;
    let gone = Event::Problem {
        problem: Problem::GroupGone,
    };
    until("reported", || other.events().contains(&gone));
    until("left", || other.together.status() == Status::default());
    assert!(other.is(FilmStatus::Playing));
}

#[test]
fn closing_waits_for_the_server() {
    let wire = Wire::start();
    let (one, other) = two(&wire, "film");
    one.together.detach();
    one.together.set_client(None);
    one.together.close(Duration::from_secs(5));
    assert_eq!(lock(&wire.inner).server.members(), 1);
    until("closed", || lock(&wire.inner).alive == 1);

    // But not for ever.
    lock(&wire.inner).how.slow = Some(("Leave", Duration::from_secs(4)));
    let started = Instant::now();
    other.together.close(Duration::from_millis(300));
    assert!(started.elapsed() < Duration::from_secs(2));
    // Nothing to wait for.
    let started = Instant::now();
    Together::new(|_| {}).close(Duration::from_secs(5));
    assert!(started.elapsed() < Duration::from_secs(1));
}

/// Joins in the background and gives the call time to be on its way.
fn join_later(app: &App) -> thread::JoinHandle<Result<(), Problem>> {
    let together = app.together.clone();
    let joining = thread::spawn(move || together.join(GROUP));
    thread::sleep(Duration::from_millis(400));
    joining
}

#[test]
fn leaving_wins_against_joining() {
    let wire = Wire::start();
    let (one, other) = (app(&wire, 0), app(&wire, 1));
    one.together.create("x").unwrap();
    lock(&wire.inner).how.slow = Some(("Join", Duration::from_secs(1)));
    let joining = join_later(&other);
    other.together.close(Duration::from_secs(10));
    assert_eq!(joining.join().unwrap(), Err(Problem::Connection));
    assert_eq!(lock(&wire.inner).server.members(), 1);

    // The old answer comes late, and is not taken for that of the new group.
    let joining = join_later(&other);
    other.together.leave();
    joining.join().unwrap().unwrap_err();
    other.together.create("mine").unwrap();
    assert_eq!(other.together.status().group.unwrap().name, "mine");
}

#[test]
fn leaving_while_going_to_another_group() {
    let wire = Wire::start();
    let (one, _other) = two(&wire, "film");
    lock(&wire.inner).how.slow = Some(("Leave", Duration::from_secs(1)));
    // Waits until the old group is left.
    let joining = join_later(&one);
    one.together.close(Duration::from_secs(5));
    assert_eq!(lock(&wire.inner).server.members(), 1);
    assert_eq!(joining.join().unwrap(), Err(Problem::Connection));
    assert_eq!(one.together.status(), Status::default());
}

#[test]
fn nothing_blocks_while_the_server_is_slow() {
    let wire = Wire::start();
    let (one, other) = two(&wire, "film");
    lock(&wire.inner).how.slow = Some(("Pause", Duration::from_secs(3)));
    let started = Instant::now();
    one.together.request(Request::Pause);
    one.open("other", 0.0);
    one.together.film_changed(FilmStatus::Loading);
    one.together.status();
    one.together.detach();
    one.together.leave();
    assert!(started.elapsed() < Duration::from_millis(500));
    // Leaving overtakes what is stuck, and a new group is not mixed up with the old one.
    one.together.join(GROUP).unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
    until("both are there", || lock(&wire.inner).server.members() == 2);
    drop(other);
}

#[test]
fn the_same_user_again_is_no_change() {
    let wire = Wire::start();
    let (one, _other) = two(&wire, "film");
    one.together.set_client(Some(client(&wire, 0)));
    assert!(one.together.status().group.is_some());
    one.together.set_client(Some(client(&wire, 5)));
    assert!(one.together.status().group.is_none());
    // The old sign-in was still used for leaving.
    assert_eq!(lock(&wire.inner).server.members(), 1);
}

#[test]
fn everything_ends_with_the_last_handle() {
    let wire = Wire::start();
    let together = Together::new(|_| {});
    together.set_client(Some(client(&wire, 0)));
    together.create("x").unwrap();
    let copy = together.clone();
    drop(together);
    thread::sleep(Duration::from_millis(200));
    assert_eq!(lock(&wire.inner).alive, 1);
    drop(copy);
    until("closed", || lock(&wire.inner).alive == 0);
    assert!(!lock(&wire.inner).server.exists);
}
