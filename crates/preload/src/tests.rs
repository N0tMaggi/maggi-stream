#![allow(clippy::unwrap_used)]

use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use maggi_jellyfin::{Device, ServerAddress, Session, User};
use serde_json::{Value, json};

use super::*;

const SIZE: usize = 600_000;
const PLENTY: u64 = 1 << 40;

/// Two seasons with three episodes each: `s1e1` to `s2e3`.
#[derive(Default)]
struct Library {
    played: HashSet<String>,
    /// First byte and name of every requested file.
    requests: Vec<(String, u64)>,
    /// What the server claims about the size of its files.
    claimed: Option<u64>,
    /// Ends the next transfer after so many bytes.
    cut: Option<usize>,
}

struct Fixture {
    address: String,
    library: Arc<Mutex<Library>>,
    folder: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn content(id: &str) -> Vec<u8> {
    id.bytes().cycle().take(SIZE).collect()
}

fn item(library: &Library, id: &str) -> Value {
    json!({
        "Id": id, "Name": format!("Episode {id}"), "Type": "Episode", "SeriesId": "show",
        "SeasonId": &id[..2], "UserData": { "Played": library.played.contains(id) },
        "MediaSources": [{ "Id": format!("{id}v"), "Size": library.claimed.unwrap_or(SIZE as u64) }],
    })
}

fn answer(mut stream: TcpStream, library: &Mutex<Library>) {
    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
    let first = lines.next().unwrap().unwrap();
    let mut from = 0;
    for line in lines
        .map_while(Result::ok)
        .take_while(|line| !line.is_empty())
    {
        if let Some(range) = line.to_lowercase().strip_prefix("range: bytes=") {
            from = range.trim_end_matches('-').parse().unwrap();
        }
    }
    let target = first.split(' ').nth(1).unwrap();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut library = library.lock().unwrap();
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let list = |items: Vec<Value>| json!({ "Items": items }).to_string().into_bytes();
    let (status, body, cut) = match parts[..] {
        ["Items", id] => (200, item(&library, id).to_string().into_bytes(), None),
        ["Shows", _, "Seasons"] => {
            let seasons = ["s1", "s2"].map(|id| json!({ "Id": id, "Name": id, "Type": "Season" }));
            (200, list(seasons.to_vec()), None)
        }
        ["Shows", _, "Episodes"] => {
            let season = if query.contains("s2") { "s2" } else { "s1" };
            let episodes = (1..=3).map(|n| item(&library, &format!("{season}e{n}")));
            (200, list(episodes.collect()), None)
        }
        ["Videos", id, "stream"] => {
            library.requests.push((id.to_owned(), from as u64));
            (206, content(id)[from..].to_vec(), library.cut.take())
        }
        _ => (404, Vec::new(), None),
    };
    drop(library);
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nConnection: close\r\nContent-Length: {}\r\n\
         Content-Range: bytes {from}-{}/{SIZE}\r\n\r\n",
        body.len(),
        SIZE - 1
    );
    let _ = stream.write_all(&body[..cut.unwrap_or(body.len())]);
}

impl Fixture {
    fn new(name: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let library = Arc::new(Mutex::new(Library::default()));
        let shared = Arc::clone(&library);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let shared = Arc::clone(&shared);
                thread::spawn(move || answer(stream.unwrap(), &shared));
            }
        });
        let folder =
            std::env::temp_dir().join(format!("maggi-preload-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        Self {
            address,
            library,
            folder,
        }
    }

    fn client(&self) -> Client {
        let device = Device {
            client: "test".into(),
            name: "test".into(),
            id: "test".into(),
            version: "1".into(),
        };
        let session = Session {
            token: serde_json::from_value(json!("t")).unwrap(),
            user: User {
                id: "u".into(),
                name: "n".into(),
                avatar_tag: None,
                can_manage_subtitles: false,
            },
        };
        Client::new(&ServerAddress::parse(&self.address).unwrap(), device)
            .with_session(Some(session))
    }

    fn open(&self, limit: usize) -> Preloader {
        let preloader = Preloader::with_disk(self.folder.clone(), |_| Some(PLENTY));
        preloader.configure(limit as u64, 0);
        preloader.set_client(Some(self.client()));
        preloader
    }

    fn requests(&self) -> Vec<(String, u64)> {
        self.library.lock().unwrap().requests.clone()
    }
}

fn play(preloader: &Preloader, id: &str) -> Option<PathBuf> {
    preloader.play(id, &format!("{id}v"), Some(SIZE as u64))
}

/// Shows `id` with a full buffer.
fn watch(preloader: &Preloader, id: &str, count: usize, limit: usize) {
    preloader.configure(limit as u64, count);
    preloader.watching(id);
    preloader.observe(&film(10.0, true));
}

fn film(ahead: f64, buffer_full: bool) -> PlayerState {
    PlayerState {
        status: Playing::Playing,
        position_seconds: 100.0,
        buffered_seconds: 100.0 + ahead,
        duration_seconds: 1000.0,
        buffer_full,
        ..PlayerState::default()
    }
}

fn done(preloader: &Preloader) -> Vec<String> {
    let films = preloader.status().films.into_iter();
    films.filter(|f| f.done).map(|f| f.item_id).collect()
}

#[track_caller]
fn until(what: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !what() {
        assert!(Instant::now() < end, "waited too long");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn loads_the_next_episodes_into_the_next_season() {
    let fixture = Fixture::new("next");
    let preloader = fixture.open(10 * SIZE);
    watch(&preloader, "s1e2", 2, 10 * SIZE);
    until(|| done(&preloader) == ["s1e3", "s2e1"]);
    let file = play(&preloader, "s1e3").unwrap();
    assert_eq!(fs::read(file).unwrap(), content("s1e3"));
    assert_eq!(play(&preloader, "s1e2"), None);
    assert_eq!(preloader.status().bytes, 2 * SIZE as u64);
    assert_eq!(preloader.status().problem, None);
}

#[test]
fn a_restart_keeps_what_is_there() {
    let fixture = Fixture::new("restart");
    let preloader = fixture.open(10 * SIZE);
    watch(&preloader, "s1e1", 1, 10 * SIZE);
    until(|| done(&preloader) == ["s1e2"]);
    drop(preloader);
    let preloader = fixture.open(10 * SIZE);
    assert_eq!(done(&preloader), ["s1e2"]);
    // The server has another file by now.
    assert_eq!(preloader.play("s1e2", "s1e2v", Some(1)), None);
    assert!(done(&preloader).is_empty());
}

#[test]
fn goes_on_after_a_lost_connection() {
    let fixture = Fixture::new("lost");
    fixture.library.lock().unwrap().cut = Some(300_000);
    let preloader = fixture.open(10 * SIZE);
    watch(&preloader, "s1e1", 1, 10 * SIZE);
    until(|| preloader.status().problem == Some(Problem::Connection));
    assert_eq!(preloader.status().films[0].percent, 50);
    until(|| done(&preloader) == ["s1e2"]);
    let file = play(&preloader, "s1e2").unwrap();
    assert_eq!(fs::read(file).unwrap(), content("s1e2"));
    assert_eq!(
        fixture.requests(),
        [("s1e2".into(), 0), ("s1e2".into(), 300_000)]
    );
}

#[test]
fn watched_episodes_go_but_not_the_one_on_screen() {
    let fixture = Fixture::new("watched");
    let preloader = fixture.open(10 * SIZE);
    watch(&preloader, "s1e1", 1, 10 * SIZE);
    until(|| done(&preloader) == ["s1e2"]);
    assert!(play(&preloader, "s1e2").is_some());
    fixture.library.lock().unwrap().played.insert("s1e2".into());
    watch(&preloader, "s1e2", 1, 10 * SIZE);
    until(|| done(&preloader) == ["s1e2", "s1e3"]);
    preloader.clear();
    assert_eq!(done(&preloader), ["s1e2"]);
    watch(&preloader, "s1e3", 0, 10 * SIZE);
    until(|| preloader.status().films.is_empty());
    until(|| fs::read_dir(&fixture.folder).unwrap().count() == 1);
}

#[test]
fn seeing_a_series_again_does_not_remove_it_at_once() {
    let fixture = Fixture::new("again");
    let all = ["s1e1", "s1e2", "s1e3"].map(String::from);
    fixture.library.lock().unwrap().played.extend(all);
    let preloader = fixture.open(10 * SIZE);
    watch(&preloader, "s1e1", 2, 10 * SIZE);
    until(|| done(&preloader).len() == 2);
    watch(&preloader, "s1e2", 2, 10 * SIZE);
    until(|| done(&preloader) == ["s1e2", "s1e3", "s2e1"]);
}

#[test]
fn older_episodes_make_room_but_not_a_season_somebody_asked_for() {
    let fixture = Fixture::new("room");
    let preloader = fixture.open(2 * SIZE);
    watch(&preloader, "s1e1", 1, 2 * SIZE);
    until(|| done(&preloader) == ["s1e2"]);
    watch(&preloader, "s2e1", 2, 2 * SIZE);
    until(|| done(&preloader) == ["s2e2", "s2e3"]);

    preloader.load_season("show", "s2");
    watch(&preloader, "s1e1", 1, 2 * SIZE);
    until(|| preloader.status().problem == Some(Problem::Space));
    assert_eq!(done(&preloader), ["s2e2", "s2e3"]);
    preloader.configure(PLENTY, 1);
    until(|| done(&preloader).len() == 4);
    assert_eq!(preloader.status().problem, None);
    preloader.remove_season("s2");
    assert_eq!(done(&preloader), ["s1e2"]);
}

#[test]
fn a_season_is_loaded_without_what_has_been_watched() {
    let fixture = Fixture::new("season");
    fixture.library.lock().unwrap().played.insert("s1e1".into());
    let preloader = fixture.open(10 * SIZE);
    preloader.load_season("show", "s1");
    until(|| done(&preloader) == ["s1e2", "s1e3"]);
}

#[test]
fn an_almost_full_disk_is_left_alone() {
    let fixture = Fixture::new("full");
    let preloader = Preloader::with_disk(fixture.folder.clone(), |_| Some(5 << 30));
    preloader.configure(PLENTY, 1);
    preloader.set_client(Some(fixture.client()));
    watch(&preloader, "s1e1", 1, 10 * SIZE);
    until(|| preloader.status().problem == Some(Problem::Space));
    assert!(fixture.library.lock().unwrap().requests.is_empty());
}

#[test]
fn an_absurd_size_does_not_get_around_the_limit() {
    let fixture = Fixture::new("absurd");
    fixture.library.lock().unwrap().claimed = Some(u64::MAX);
    let preloader = fixture.open(10 * SIZE);
    preloader.load_season("show", "s1");
    until(|| preloader.status().problem == Some(Problem::Space));
    assert!(fixture.requests().is_empty());
}

#[test]
fn the_film_on_screen_comes_first() {
    let fixture = Fixture::new("busy");
    let preloader = fixture.open(10 * SIZE);
    preloader.configure(PLENTY, 1);
    preloader.watching("s1e1");
    until(|| !preloader.status().films.is_empty());
    let busy = |ahead, full| {
        preloader.observe(&film(ahead, full));
        preloader.0.lock().busy
    };
    assert!(busy(3.0, false));
    assert!(busy(15.0, false));
    thread::sleep(Duration::from_millis(200));
    assert!(fixture.requests().is_empty());
    assert!(!busy(20.0, false));
    until(|| done(&preloader) == ["s1e2"]);

    assert!(!busy(11.0, false));
    assert!(busy(9.0, false));
    // A large film whose buffer never holds more than a few seconds.
    assert!(!busy(4.0, true));
    assert!(!busy(3.0, false));
    assert!(busy(2.0, false));
    preloader.stopped();
    assert!(!busy(2.0, false));
}

#[test]
fn a_file_that_does_not_play_comes_from_the_server_next_time() {
    let fixture = Fixture::new("broken");
    let preloader = fixture.open(10 * SIZE);
    watch(&preloader, "s1e1", 1, 10 * SIZE);
    until(|| done(&preloader) == ["s1e2"]);
    preloader.watching("s1e2");
    assert_eq!(preloader.on_screen("s1e2", "s1e2v"), None);
    let path = play(&preloader, "s1e2");
    assert!(path.is_some());
    assert_eq!(preloader.on_screen("s1e2", "s1e2v"), path);
    let failed = |error: &str| PlayerState {
        status: Playing::Error,
        error: Some(error.into()),
        ..PlayerState::default()
    };
    preloader.observe(&failed("audio output initialization failed"));
    assert!(play(&preloader, "s1e2").is_some());
    preloader.observe(&failed("unrecognized file format"));
    assert_eq!(play(&preloader, "s1e2"), None);
}

#[test]
fn turned_off_it_stops_and_keeps_only_what_is_complete() {
    let fixture = Fixture::new("off");
    let preloader = fixture.open(10 * SIZE);
    watch(&preloader, "s1e1", 1, 10 * SIZE);
    until(|| done(&preloader) == ["s1e2"]);
    preloader.watching("s1e2");
    until(|| preloader.status().films.len() == 2);
    preloader.configure(PLENTY, 0);
    assert_eq!(done(&preloader), ["s1e2"]);
    assert_eq!(preloader.status().films.len(), 1);
}

#[test]
fn another_file_on_the_server_starts_from_the_beginning() {
    let fixture = Fixture::new("changed");
    fixture.library.lock().unwrap().cut = Some(300_000);
    let preloader = fixture.open(10 * SIZE);
    watch(&preloader, "s1e1", 1, 10 * SIZE);
    until(|| preloader.status().problem == Some(Problem::Connection));
    preloader.0.lock().entries[0].listed = Some(1);
    until(|| done(&preloader) == ["s1e2"]);
    assert_eq!(fixture.requests(), [("s1e2".into(), 0), ("s1e2".into(), 0)]);
}
