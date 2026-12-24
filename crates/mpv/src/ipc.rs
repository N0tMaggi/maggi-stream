//! mpv's JSON IPC protocol: one JSON object per line, replies carry the id of
//! the request, everything else is an event.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::platform::Pipe;

const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_LINE: usize = 8 * 1024 * 1024;

/// Splits a byte stream into lines.
#[derive(Default)]
struct Framer {
    buffer: Vec<u8>,
}

impl Framer {
    fn push(&mut self, data: &[u8], mut line: impl FnMut(&[u8])) -> Result<()> {
        let mut rest = data;
        while let Some(end) = rest.iter().position(|b| *b == b'\n') {
            if self.buffer.is_empty() {
                line(&rest[..end]);
            } else {
                self.buffer.extend_from_slice(&rest[..end]);
                line(&self.buffer);
                self.buffer.clear();
            }
            rest = &rest[end + 1..];
        }
        if self.buffer.len() + rest.len() > MAX_LINE {
            return Err(Error::Oversized);
        }
        self.buffer.extend_from_slice(rest);
        Ok(())
    }
}

#[derive(Debug, PartialEq)]
enum Incoming {
    Reply {
        id: u64,
        result: std::result::Result<Value, String>,
    },
    Event(Value),
}

fn parse(line: &[u8]) -> Option<Incoming> {
    let mut message: Value = serde_json::from_slice(line).ok()?;
    if message.get("event").is_some() {
        return Some(Incoming::Event(message));
    }
    let id = message.get("request_id")?.as_u64()?;
    let result = match message.get("error").and_then(Value::as_str) {
        Some("success") => Ok(message
            .get_mut("data")
            .map(Value::take)
            .unwrap_or(Value::Null)),
        Some(reason) => Err(reason.to_owned()),
        None => Err("malformed reply".to_owned()),
    };
    Some(Incoming::Reply { id, result })
}

type Reply = std::result::Result<Value, String>;
type Pending = Arc<Mutex<HashMap<u64, SyncSender<Reply>>>>;

fn lock(pending: &Pending) -> MutexGuard<'_, HashMap<u64, SyncSender<Reply>>> {
    pending.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Connection {
    pipe: Arc<Pipe>,
    pending: Pending,
    next_id: AtomicU64,
    write_lock: Mutex<()>,
}

impl Connection {
    /// `on_event` runs on the reader thread and must not send commands. It
    /// receives `None` exactly once, when the connection has ended.
    pub fn open(
        pipe: Pipe,
        mut on_event: impl FnMut(Option<Value>) + Send + 'static,
    ) -> Result<Self> {
        let pipe = Arc::new(pipe);
        let pending = Pending::default();
        let (reader, waiting) = (Arc::clone(&pipe), Arc::clone(&pending));
        thread::Builder::new()
            .name("mpv-ipc".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let mut framer = Framer::default();
                let mut chunk = vec![0; 16 * 1024];
                while let Ok(count @ 1..) = reader.read(&mut chunk) {
                    let framed = framer.push(&chunk[..count], |line| match parse(line) {
                        Some(Incoming::Reply { id, result }) => {
                            if let Some(waiter) = lock(&waiting).remove(&id) {
                                // The waiter may have timed out already.
                                let _ = waiter.try_send(result);
                            }
                        }
                        Some(Incoming::Event(event)) => on_event(Some(event)),
                        None => {}
                    });
                    if framed.is_err() {
                        break;
                    }
                }
                lock(&waiting).clear();
                on_event(None);
            })?;
        Ok(Self {
            pipe,
            pending,
            next_id: AtomicU64::new(1),
            write_lock: Mutex::new(()),
        })
    }

    /// Sends a command and waits for its reply. `command` is mpv's argument list.
    pub fn command(&self, command: Value) -> Result<Value> {
        let name = command
            .get(0)
            .and_then(Value::as_str)
            .or_else(|| command.get("name").and_then(Value::as_str))
            .unwrap_or("command")
            .to_owned();
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut line = json!({ "command": command, "request_id": id }).to_string();
        line.push('\n');

        let (sender, receiver) = mpsc::sync_channel(1);
        lock(&self.pending).insert(id, sender);
        let sent = {
            let _guard = self
                .write_lock
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            self.pipe.write_all(line.as_bytes())
        };
        if sent.is_err() {
            lock(&self.pending).remove(&id);
            return Err(Error::Closed);
        }
        match receiver.recv_timeout(REPLY_TIMEOUT) {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(reason)) => Err(Error::Command {
                command: name,
                reason,
            }),
            Err(RecvTimeoutError::Disconnected) => Err(Error::Closed),
            Err(RecvTimeoutError::Timeout) => {
                lock(&self.pending).remove(&id);
                Err(Error::Timeout)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(chunks: &[&str]) -> Vec<String> {
        let mut framer = Framer::default();
        let mut out = Vec::new();
        for chunk in chunks {
            framer
                .push(chunk.as_bytes(), |l| {
                    out.push(String::from_utf8_lossy(l).into_owned())
                })
                .unwrap();
        }
        out
    }

    #[test]
    fn joins_split_lines_and_splits_joined_ones() {
        assert_eq!(
            lines(&["{\"a\"", ":1}\n{\"b\":2}\n{", "}\n"]),
            ["{\"a\":1}", "{\"b\":2}", "{}"]
        );
        assert_eq!(lines(&["no newline yet"]), Vec::<String>::new());
    }

    #[test]
    fn refuses_endless_lines() {
        let mut framer = Framer::default();
        let chunk = vec![b'x'; MAX_LINE];
        assert!(framer.push(&chunk, |_| {}).is_ok());
        assert!(matches!(framer.push(b"x", |_| {}), Err(Error::Oversized)));
    }

    #[test]
    fn tells_replies_and_events_apart() {
        assert_eq!(
            parse(br#"{"data":5,"request_id":7,"error":"success"}"#),
            Some(Incoming::Reply {
                id: 7,
                result: Ok(json!(5))
            })
        );
        assert_eq!(
            parse(br#"{"request_id":8,"error":"property not found"}"#),
            Some(Incoming::Reply {
                id: 8,
                result: Err("property not found".into())
            })
        );
        assert!(matches!(
            parse(br#"{"event":"idle"}"#),
            Some(Incoming::Event(_))
        ));
        assert_eq!(parse(b"garbage"), None);
    }
}
