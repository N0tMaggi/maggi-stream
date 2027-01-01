//! Against `tools/mock-jellyfin`, which follows Jellyfin more closely:
//! `MOCK_JELLYFIN_PORT=8347 node tools/mock-jellyfin/src/main.ts`, then
//! `cargo test -p maggi-together mock -- --ignored --nocapture --test-threads 1`

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use maggi_jellyfin::{Client, Device, ItemKind, ItemQuery, Method, ServerAddress};
use serde_json::{Value, json};

use super::app::{App, apart};
use super::film::Behaviour;
use super::wire::until;
use crate::{Event, FilmStatus, GroupState, Problem, Request, Status};

fn signed_in(user: &str) -> Client {
    let address = std::env::var("MOCK_JELLYFIN").unwrap_or("http://127.0.0.1:8347".into());
    let device = Device {
        client: "maggi-stream".into(),
        name: "Test".into(),
        id: Device::new_id().unwrap(),
        version: "0.1.0".into(),
    };
    let client = Client::new(&ServerAddress::parse(&address).unwrap(), device);
    let session = client.sign_in(user, user).unwrap();
    client.with_session(Some(session))
}

fn control(client: &Client, name: &str, body: Value) {
    let path = format!("/__mock/{name}");
    let answer = client.request(Method::Post, &path, &[], Some(&body));
    answer.unwrap();
}

fn first(client: &Client, kind: ItemKind) -> String {
    let query = ItemQuery {
        kinds: vec![kind],
        ..ItemQuery::default()
    };
    client.items(&query).unwrap().items[0].id.clone()
}

fn episodes(client: &Client) -> Vec<String> {
    let series = first(client, ItemKind::Series);
    let seasons = client.seasons(&series).unwrap();
    let season = seasons.iter().find(|s| s.season_number == Some(1)).unwrap();
    let episodes = client.episodes(&series, &season.id).unwrap();
    episodes.into_iter().map(|episode| episode.id).collect()
}

fn both_play(one: &App, other: &App) -> bool {
    let plays = |app: &App| {
        app.is(FilmStatus::Playing) && app.together.status().state == GroupState::Playing
    };
    plays(one) && plays(other) && one.item() == other.item()
}

/// Gives the apps time to settle and says how far they are apart.
fn measure(what: &str, one: &App, other: &App) {
    until(what, || both_play(one, other));
    thread::sleep(Duration::from_secs(4));
    until(what, || both_play(one, other));
    let apart = apart(one, other) * 1000.0;
    println!("{what}: {apart:.0} ms apart");
    // Each of them may be 40 ms away from the group, see `drift`.
    assert!(apart < 85.0);
}

#[test]
#[ignore = "needs the mock server"]
fn mock_session() {
    let (demo, guest) = (signed_in("demo"), signed_in("guest"));
    let titles = episodes(&demo);
    let scenarios = [
        ("plain", json!({})),
        (
            "clock of the server 90 s ahead",
            json!({ "clockShiftMs": 90_000 }),
        ),
        ("messages 150 ms late", json!({ "messageDelayMs": 150 })),
        (
            "requests 120 ms late",
            json!({ "requestDelayMs": 120, "requestJitterMs": 40 }),
        ),
        ("version 10.10", json!({ "version": "10.10" })),
    ];
    for (name, settings) in scenarios {
        control(&demo, "reset", json!({}));
        control(&demo, "settings", settings);
        let how = Behaviour {
            load_time: 0.4,
            ..Behaviour::default()
        };
        let one = App::new(demo.clone(), how.clone());
        let slower = Behaviour {
            load_time: 1.2,
            latency: 0.08,
            ..how
        };
        let other = App::new(guest.clone(), slower);
        one.open(&titles[0], 10.0);
        until("loaded", || one.is(FilmStatus::Playing));
        one.together.create("Film night").unwrap();
        let group = other.together.groups().unwrap().remove(0);
        other.together.join(&group.id).unwrap();
        measure(&format!("{name}, joined"), &one, &other);

        other.together.request(Request::Seek { seconds: 50.0 });
        until("there", || one.film().unwrap().at() > 49.0);
        measure(&format!("{name}, after a jump"), &one, &other);

        one.together.request(Request::Pause);
        until("paused", || {
            [&one, &other].iter().all(|app| {
                app.is(FilmStatus::Paused) && app.together.status().state == GroupState::Paused
            })
        });
        thread::sleep(Duration::from_millis(600));
        println!(
            "{name}, paused: {:.0} ms apart",
            apart(&one, &other) * 1000.0
        );
        one.together.request(Request::Play);

        until("plays", || both_play(&one, &other));
        thread::sleep(Duration::from_secs(2));
        other.film().unwrap().stall(2.5);
        until("waits", || one.is(FilmStatus::Paused));
        measure(&format!("{name}, after a stall"), &one, &other);

        control(&demo, "cut", json!({ "user": "guest" }));
        until("lost", || !other.together.status().connected);
        until("back", || other.together.status().connected);
        measure(&format!("{name}, after a lost connection"), &one, &other);

        one.together.request(Request::Next);
        until("next", || other.item().as_ref() == Some(&titles[1]));
        measure(&format!("{name}, next episode"), &one, &other);

        control(&demo, "cut", json!({}));
        until("all lost", || !one.together.status().connected);
        one.together.close(Duration::from_secs(3));
        other.together.close(Duration::from_secs(3));
        assert!(demo.sync_play_groups().unwrap().is_empty());
    }
    control(&demo, "reset", json!({}));
}

/// Starts the viewer of the mock server, which knows nothing about this crate, and compares
/// every position it prints with the film here.
#[test]
#[ignore = "needs the mock server and node"]
fn mock_second_viewer() {
    let demo = signed_in("demo");
    control(&demo, "reset", json!({}));
    let titles = episodes(&demo);
    let one = App::new(demo.clone(), Behaviour::default());
    one.open(&titles[0], 0.0);
    one.together.create("Two kinds").unwrap();

    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/mock-jellyfin/src/together-client.ts"
    );
    let arguments = ["--user", "guest", "--join", "Two kinds", "--clock-off=-5"];
    let stall = ["--stall-at", "8", "--stall-for", "3", "--for", "25"];
    let mut viewer = Command::new("node")
        .args([script, "--server", demo.server()])
        .args(arguments)
        .args(stall)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut differences = Vec::new();
    let mut waited = false;
    for line in BufReader::new(viewer.stdout.take().unwrap()).lines() {
        let event: Value = serde_json::from_str(&line.unwrap()).unwrap();
        waited |= one.is(FilmStatus::Paused);
        let Some(position) = event["position"]
            .as_f64()
            .filter(|_| event["event"] == "position")
        else {
            continue;
        };
        if let Some(film) = one.film().filter(|_| event["playing"] != false) {
            differences.push(((film.at() - position) * 1000.0).round());
        }
    }
    let _ = viewer.wait();
    println!("ms between the two, once per second: {differences:?}");
    assert!(waited, "did not wait for the stall");
    let close = differences.iter().filter(|ms| ms.abs() < 85.0).count();
    assert!(close * 10 >= differences.len() * 8 && close > 10);
    one.together.close(Duration::from_secs(3));
}

#[test]
#[ignore = "needs the mock server"]
fn mock_while_waiting() {
    let (demo, guest) = (signed_in("demo"), signed_in("guest"));
    control(&demo, "reset", json!({}));
    let titles = episodes(&demo);
    let one = App::new(demo.clone(), Behaviour::default());
    let other = App::new(guest, Behaviour::default());
    one.open(&titles[0], 5.0);
    one.together.create("Waiting").unwrap();
    let group = other.together.groups().unwrap().remove(0);
    other.together.join(&group.id).unwrap();
    until("both", || both_play(&one, &other));
    thread::sleep(Duration::from_secs(2));

    // Play while the group waits: starts without the other one, who catches up.
    other.film().unwrap().stall(8.0);
    until("waits", || one.is(FilmStatus::Paused));
    thread::sleep(Duration::from_secs(1));
    one.together.request(Request::Play);
    until("starts anyway", || one.is(FilmStatus::Playing));
    assert!(!other.is(FilmStatus::Playing));
    measure("caught up", &one, &other);

    // After such a start the server waits for nobody until the group has paused or jumped.
    one.together.request(Request::Pause);
    until("paused", || other.is(FilmStatus::Paused));
    one.together.request(Request::Play);
    until("plays", || both_play(&one, &other));
    thread::sleep(Duration::from_secs(2));

    // Pause while the group waits: nobody starts when the other one is ready.
    other.film().unwrap().stall(4.0);
    until("waits again", || one.is(FilmStatus::Paused));
    one.together.request(Request::Pause);
    thread::sleep(Duration::from_secs(8));
    for app in [&one, &other] {
        assert!(app.is(FilmStatus::Paused));
        assert_eq!(app.together.status().state, GroupState::Paused);
    }
    // A jump with Play right after it does not leave the other one behind.
    one.together.request(Request::Play);
    until("plays again", || both_play(&one, &other));
    one.together.request(Request::Seek { seconds: 60.0 });
    one.together.request(Request::Play);
    until("there", || one.film().unwrap().at() >= 60.0);
    measure("after a jump and Play", &one, &other);

    // Who closes the player holds up nobody, and is not called back by the next episode.
    other.close();
    one.together.request(Request::Next);
    until("next", || {
        one.item().as_ref() == Some(&titles[1]) && one.is(FilmStatus::Playing)
    });
    thread::sleep(Duration::from_secs(2));
    assert!(other.item().is_none() && !other.together.status().following);
    other.together.request(Request::Follow);
    until("follows", || both_play(&one, &other));
    // Small differences are caught up with 5 % more speed.
    thread::sleep(Duration::from_secs(5));
    measure("follows again", &one, &other);
    one.together.close(Duration::from_secs(3));
    other.together.close(Duration::from_secs(3));
}

#[test]
#[ignore = "needs the mock server"]
fn mock_rights() {
    let demo = signed_in("demo");
    control(&demo, "reset", json!({}));
    let [one, kid, solo] =
        ["demo", "kid", "solo"].map(|user| App::new(signed_in(user), Behaviour::default()));
    assert_eq!(kid.together.create("x"), Err(Problem::NotAllowed));
    assert_eq!(solo.together.create("x"), Err(Problem::NotAllowed));
    assert_eq!(solo.together.groups(), Err(Problem::NotAllowed));
    one.together.create("x").unwrap();
    let group = kid.together.groups().unwrap().remove(0);
    kid.together.join(&group.id).unwrap();

    // The child may not see shows, and the server says nothing about it.
    let show = episodes(&demo).remove(0);
    one.open(&show, 0.0);
    let refused = Event::Problem {
        problem: Problem::NoLibraryAccess,
    };
    until("refused", || one.events().contains(&refused));
    until("goes on alone", || one.is(FilmStatus::Playing));

    one.open(&first(&demo, ItemKind::Movie), 0.0);
    measure("a film for the child", &one, &kid);
    kid.together.leave();
    one.together.request(Request::Open {
        item_id: show.clone(),
        start_seconds: 5.0,
    });
    until("the show", || {
        one.item().as_ref() == Some(&show) && one.is(FilmStatus::Playing)
    });
    assert_ne!(one.together.status(), Status::default());
    one.together.close(Duration::from_secs(3));
}
