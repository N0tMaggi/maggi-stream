//! The imitated server on a real port, and apps with real threads in front of it.

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use maggi_jellyfin::time::{TICKS_PER_SECOND, format_utc, parse_utc};
use maggi_jellyfin::{Client, Device, ServerAddress, Session, SyncPlayCall, SyncPlayMoment};
use serde_json::{Value, json};
use tungstenite::handshake::derive_accept_key;
use tungstenite::protocol::Role;
use tungstenite::{Message, WebSocket};

use super::server::TestServer;
use crate::events::lock;

/// The clock of the server is wrong by this much.
const SHIFT: i64 = -777 * TICKS_PER_SECOND;

#[derive(Default)]
pub struct Behaviour {
    /// Answers every web socket with this status.
    pub refuse: Option<u16>,
    /// Sends every web socket there.
    pub redirect: Option<String>,
    /// Answers requests of this name late.
    pub slow: Option<(&'static str, Duration)>,
}

pub struct Inner {
    pub server: TestServer,
    pub how: Behaviour,
    /// Path and `Authorization` of every web socket that was asked for.
    pub sockets_asked: Vec<(String, String)>,
    pub alive: usize,
    sockets: HashMap<usize, Vec<Sender<String>>>,
}

#[derive(Clone)]
pub struct Wire {
    pub address: String,
    pub inner: Arc<Mutex<Inner>>,
}

pub fn client(wire: &Wire, session: usize) -> Client {
    let device = Device {
        client: "test".into(),
        name: "PC".into(),
        id: format!("device{session}"),
        version: "1".into(),
    };
    let signed_in: Session = serde_json::from_value(json!({
        "token": format!("token{session}"),
        "user": { "id": "u", "name": "n", "avatarTag": null },
    }))
    .unwrap();
    Client::new(&ServerAddress::parse(&wire.address).unwrap(), device).with_session(Some(signed_in))
}

fn server_time() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    (since.as_nanos() / 100) as i64 + SHIFT
}

impl Wire {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let wire = Self {
            address: format!("http://{}/jelly", listener.local_addr().unwrap()),
            inner: Arc::new(Mutex::new(Inner {
                server: TestServer::new(),
                how: Behaviour::default(),
                sockets_asked: Vec::new(),
                alive: 0,
                sockets: HashMap::new(),
            })),
        };
        let accepting = wire.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let wire = accepting.clone();
                thread::spawn(move || wire.serve(stream));
            }
        });
        wire
    }

    /// Ends the web sockets of a session without a word.
    pub fn cut(&self, session: usize) {
        lock(&self.inner).sockets.remove(&session);
    }

    fn deliver(inner: &mut Inner) {
        for (session, text) in inner.server.take() {
            for socket in inner.sockets.get(&session).into_iter().flatten() {
                let _ = socket.send(text.clone());
            }
        }
    }

    fn serve(&self, mut stream: TcpStream) {
        stream.set_nodelay(true).unwrap();
        let mut head = Vec::new();
        let mut byte = [0];
        while !head.ends_with(b"\r\n\r\n") {
            if !matches!(stream.read(&mut byte), Ok(1)) {
                return;
            }
            head.push(byte[0]);
        }
        let head = String::from_utf8(head).unwrap();
        let header = |name: &str| {
            head.lines().find_map(|line| {
                let (key, value) = line.split_once(": ")?;
                key.eq_ignore_ascii_case(name).then(|| value.to_owned())
            })
        };
        let path = head.split(' ').nth(1).unwrap().to_owned();
        let authorization = header("authorization").unwrap_or_default();
        let token = authorization.split("Token=\"token").nth(1);
        let session = token.and_then(|token| token.trim_end_matches('"').parse().ok());
        if let Some(key) = header("sec-websocket-key") {
            lock(&self.inner)
                .sockets_asked
                .push((path.clone(), authorization));
            self.socket(stream, &key, session);
            return;
        }
        let length = header("content-length").and_then(|length| length.parse().ok());
        let mut body = vec![0; length.unwrap_or(0)];
        stream.read_exact(&mut body).unwrap();
        let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let Some(session) = session else {
            answer(&mut stream, 401, "");
            return;
        };
        let path = path.strip_prefix("/jelly").unwrap_or_default();
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let (status, text) = self.request(session, path, query, &body);
        answer(&mut stream, status, &text);
    }

    fn request(&self, session: usize, path: &str, query: &str, body: &Value) -> (u16, String) {
        let slow = lock(&self.inner).how.slow;
        if let Some((_, time)) = slow.filter(|(name, _)| path.ends_with(name)) {
            thread::sleep(time);
        }
        if path == "/GetUtcTime" {
            let time = format_utc(server_time());
            let answer = json!({ "RequestReceptionTime": time, "ResponseTransmissionTime": time });
            return (200, answer.to_string());
        }
        if path == "/SyncPlay/List" {
            return (200, lock(&self.inner).server.groups().to_string());
        }
        if let Some(name) = path.strip_prefix("/SyncPlay/") {
            let call = read_call(name, body);
            let mut inner = lock(&self.inner);
            let known = inner.server.call(server_time(), session, &call);
            Self::deliver(&mut inner);
            return (if known { 204 } else { 403 }, String::new());
        }
        library(path, query).map_or((404, String::new()), |found| (200, found.to_string()))
    }

    fn socket(&self, mut stream: TcpStream, key: &str, session: Option<usize>) {
        let (to, messages) = channel();
        {
            let mut inner = lock(&self.inner);
            if let Some(target) = &inner.how.redirect {
                let head = format!("HTTP/1.1 302 Found\r\nLocation: {target}\r\n\r\n");
                let _ = stream.write_all(head.as_bytes());
                return;
            }
            let Some(session) = session.filter(|_| inner.how.refuse.is_none()) else {
                answer(&mut stream, inner.how.refuse.unwrap_or(401), "");
                return;
            };
            inner.alive += 1;
            inner.sockets.entry(session).or_default().push(to);
        }
        let session = session.unwrap_or_default();
        let head = format!(
            "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\
             Sec-WebSocket-Accept: {}\r\n\r\n",
            derive_accept_key(key.as_bytes())
        );
        stream.write_all(head.as_bytes()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_millis(2)))
            .unwrap();
        talk(
            &mut WebSocket::from_raw_socket(stream, Role::Server, None),
            &messages,
        );

        let mut inner = lock(&self.inner);
        inner.alive -= 1;
        if let Some(sockets) = inner.sockets.get_mut(&session) {
            sockets.retain(|socket| socket.send(String::new()).is_ok());
            if !sockets.is_empty() {
                return;
            }
        }
        inner.sockets.remove(&session);
        inner.server.leave(session);
        Self::deliver(&mut inner);
    }
}

/// Until one of both ends it.
fn talk(socket: &mut WebSocket<TcpStream>, messages: &Receiver<String>) {
    let hello = json!({ "MessageType": "ForceKeepAlive", "Data": 60 });
    let _ = socket.send(Message::text(hello.to_string()));
    loop {
        loop {
            match messages.try_recv() {
                Ok(text) if text.is_empty() => {}
                Ok(text) => {
                    if socket.send(Message::text(text)).is_err() {
                        return;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                // Cut.
                Err(_) => return,
            }
        }
        match socket.read() {
            Ok(Message::Text(text)) if text.contains("KeepAlive") => {
                let _ = socket.send(Message::text(
                    json!({ "MessageType": "KeepAlive" }).to_string(),
                ));
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
    }
}

fn answer(stream: &mut TcpStream, status: u16, body: &str) {
    let head = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
}

fn read_call(name: &str, body: &Value) -> SyncPlayCall {
    let text = |key: &str| body[key].as_str().unwrap().to_owned();
    let number = |key: &str| body[key].as_i64().unwrap();
    let moment = || SyncPlayMoment {
        when: parse_utc(&text("When")).unwrap(),
        position: number("PositionTicks"),
        playing: body["IsPlaying"].as_bool().unwrap(),
        playlist_item: text("PlaylistItemId"),
    };
    match name {
        "New" => SyncPlayCall::Create(text("GroupName")),
        "Join" => SyncPlayCall::Join(text("GroupId")),
        "Leave" => SyncPlayCall::Leave,
        "SetNewQueue" => SyncPlayCall::Queue {
            items: serde_json::from_value(body["PlayingQueue"].clone()).unwrap(),
            start: number("StartPositionTicks"),
        },
        "Unpause" => SyncPlayCall::Unpause,
        "Pause" => SyncPlayCall::Pause,
        "Seek" => SyncPlayCall::Seek(number("PositionTicks")),
        "NextItem" => SyncPlayCall::Next(text("PlaylistItemId")),
        "PreviousItem" => SyncPlayCall::Previous(text("PlaylistItemId")),
        "Buffering" => SyncPlayCall::Buffering(moment()),
        "Ready" => SyncPlayCall::Ready(moment()),
        "SetIgnoreWait" => SyncPlayCall::IgnoreWait(body["IgnoreWait"].as_bool().unwrap()),
        "Ping" => SyncPlayCall::Ping(number("Ping")),
        other => panic!("{other}"),
    }
}

/// A series with specials and two seasons. Every other title is a film.
fn library(path: &str, query: &str) -> Option<Value> {
    let episode = |id: &str, season: &str| json!({ "Id": id, "Name": id, "Type": "Episode", "SeriesId": "show", "SeasonId": season });
    let season = |id: &str, number: u32| json!({ "Id": id, "Name": id, "Type": "Season", "IndexNumber": number });
    let list = |items: Vec<Value>| json!({ "Items": items, "TotalRecordCount": items.len() });
    match path {
        "/Items/missing" => None,
        "/Items/e1" | "/Items/e2" => Some(episode(&path[7..], "s1")),
        "/Items/x1" => Some(episode("x1", "s0")),
        "/Shows/show/Seasons" => Some(list(vec![
            season("s1", 1),
            season("s0", 0),
            season("s2", 2),
        ])),
        "/Shows/show/Episodes" => Some(list(match query.split(['=', '&']).nth(1)? {
            "s1" => vec![
                episode("e1", "s1"),
                episode("x1", "s0"),
                episode("e2", "s1"),
            ],
            "s0" => vec![episode("x1", "s0"), episode("x2", "s0")],
            _ => vec![episode("e3", "s2")],
        })),
        _ => Some(json!({ "Id": path.strip_prefix("/Items/")?, "Name": "Film", "Type": "Movie" })),
    }
}

/// Waits for something that other threads do.
#[track_caller]
pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(20), "never: {what}");
        thread::sleep(Duration::from_millis(5));
    }
}
