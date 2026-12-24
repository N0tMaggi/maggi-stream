//! The side of the app: starts the helper process, tells it where the film is and hands
//! its subtitles to mpv.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use std::{env, fs, process};

use maggi_mpv::{ChildProcess, Player, Status};
use serde_json::{Value, json};
use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};

use crate::WORKER_ARGUMENT;
use crate::cues::srt;
use crate::error::{Error, Result};
use crate::model::Model;
use crate::progress::Progress;
use crate::protocol::{Answer, Job, Language, Position};
use crate::store::{Script, Store};

const TICK: Duration = Duration::from_millis(250);
const SAVE: Duration = Duration::from_secs(60);
/// Every reload makes mpv read the file again. With enough in store it can wait.
const RELOAD: Duration = Duration::from_secs(10);
/// Seconds of subtitles in mpv that are enough for that.
const PLENTY: f64 = 20.0;
/// Seconds in store below which not even a visible subtitle delays a reload.
const URGENT: f64 = 3.0;
/// Seconds the position moves before the helper hears about it.
const MOVED: f64 = 1.0;

/// What to listen to.
#[derive(Debug, Clone)]
pub struct Film {
    /// Names film and sound track, to find finished subtitles again.
    pub name: String,
    /// The original file, not a converted stream.
    pub url: String,
    pub headers: BTreeMap<String, String>,
    /// Place among the audio tracks inside the file, `None` for the default track.
    pub audio: Option<usize>,
    /// The track has a center channel.
    pub center: bool,
    /// `None` when nobody knows.
    pub spoken: Option<Language>,
    pub duration: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// There are no subtitles yet for what is on screen.
    Working,
    Ready,
    /// Over, no further subtitles will come.
    Failed,
}

enum Message {
    Answer(Answer),
    /// The helper has ended.
    Gone,
    Stop,
}

/// Subtitles for the film that is playing, until this is dropped.
pub struct Captions {
    messages: Sender<Message>,
    thread: Option<JoinHandle<()>>,
}

impl Captions {
    /// `folder` keeps finished subtitles. `mpv` and `cache` are the same as for `player`.
    pub fn start(
        film: Film,
        target: Language,
        model: &Model,
        folder: &Path,
        (mpv, cache): (PathBuf, PathBuf),
        player: Arc<Player>,
        on_event: impl Fn(Event) + Send + 'static,
    ) -> Result<Self> {
        let store = Store::new(folder, &format!("{}\n{}", film.name, target.code()));
        let script = store.load();
        let job = Job {
            mpv,
            cache,
            user_agent: concat!("maggi-stream/", env!("CARGO_PKG_VERSION")).into(),
            model: model.folder().to_owned(),
            url: film.url,
            headers: film.headers,
            audio: film.audio,
            center: film.center,
            spoken: film.spoken,
            target,
            position: player.state().position_seconds,
            duration: film.duration,
            covered: script.progress.stretches().to_vec(),
        };
        let mut helper = ChildProcess::start(
            Command::new(env::current_exe().map_err(Error::Helper)?)
                .arg(WORKER_ARGUMENT)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                // The picture always goes first.
                .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS),
        )
        .map_err(Error::Helper)?;
        let (mut input, output) = helper
            .take_pipes()
            .ok_or_else(|| Error::Helper(std::io::ErrorKind::BrokenPipe.into()))?;
        send(&mut input, &job).map_err(Error::Helper)?;

        let (messages, inbox) = mpsc::channel();
        let answers = messages.clone();
        thread::Builder::new()
            .name("captions-answers".into())
            .spawn(move || {
                for line in BufReader::new(output).lines().map_while(|line| line.ok()) {
                    if let Ok(answer) = serde_json::from_str(&line)
                        && answers.send(Message::Answer(answer)).is_err()
                    {
                        return;
                    }
                }
                let _ = answers.send(Message::Gone);
            })
            .map_err(Error::Helper)?;
        let show = Show {
            file: folder.join(format!("showing-{}.srt", process::id())),
            helper,
            input,
            player,
            store,
            script,
            shown: None,
            told: job.position,
            on_event: Box::new(on_event),
            last_event: None,
            saved: Instant::now(),
            changed: false,
        };
        let thread = thread::Builder::new()
            .name("captions".into())
            .spawn(move || show.run(&inbox))
            .map_err(Error::Helper)?;
        Ok(Self {
            messages,
            thread: Some(thread),
        })
    }
}

impl Drop for Captions {
    fn drop(&mut self) {
        let _ = self.messages.send(Message::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn send(input: &mut ChildStdin, line: &impl serde::Serialize) -> std::io::Result<()> {
    let mut text = serde_json::to_string(line)?;
    text.push('\n');
    input.write_all(text.as_bytes())
}

/// What mpv has.
struct Shown {
    progress: Progress,
    at: Instant,
    complete: bool,
}

struct Show {
    file: PathBuf,
    helper: ChildProcess,
    input: ChildStdin,
    player: Arc<Player>,
    store: Store,
    script: Script,
    shown: Option<Shown>,
    /// The position the helper knows.
    told: f64,
    on_event: Box<dyn Fn(Event) + Send>,
    last_event: Option<Event>,
    saved: Instant,
    changed: bool,
}

impl Show {
    fn run(mut self, inbox: &Receiver<Message>) {
        let mut helping = true;
        loop {
            match inbox.recv_timeout(TICK) {
                Ok(Message::Answer(Answer::Done { from, to, cues })) => {
                    self.script.add(from, to, cues);
                    self.changed = true;
                    if let Some(shown) = &mut self.shown {
                        shown.complete = false;
                    }
                }
                Ok(Message::Answer(Answer::Failed { .. }) | Message::Gone) if helping => {
                    // What is there stays on.
                    helping = false;
                    self.tell(Event::Failed);
                }
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick(helping);
        }
        if let Some(id) = self.track().and_then(|track| track["id"].as_i64()) {
            let _ = self.player.mpv().command(json!(["sub-remove", id]));
        }
        self.save();
        let _ = fs::remove_file(&self.file);
        // It notices the closed input only between two phrases.
        drop(self.input);
        self.helper.finish(Duration::ZERO);
    }

    fn tick(&mut self, helping: bool) {
        let state = self.player.state();
        let loaded = !matches!(state.status, Status::Idle | Status::Loading | Status::Error)
            && state.duration_seconds > 0.0;
        if !loaded {
            return;
        }
        let position = state.position_seconds;
        if helping && (position - self.told).abs() >= MOVED {
            // Fails only when the helper has gone, which is noticed elsewhere.
            let _ = send(&mut self.input, &Position { position });
            self.told = position;
        }
        self.show(position);
        if helping {
            let left = self.script.progress.next_gap(position) - position;
            let waiting = left < 0.5 && position < state.duration_seconds - 5.0;
            self.tell(if waiting {
                Event::Working
            } else {
                Event::Ready
            });
        }
        if self.changed && self.saved.elapsed() > SAVE {
            self.save();
        }
    }

    fn show(&mut self, position: f64) {
        let track = self.track();
        if let (Some(track), Some(shown)) = (&track, &self.shown) {
            let left = shown.progress.next_gap(position) - position;
            let visible = self
                .script
                .cues()
                .iter()
                .any(|cue| cue.from <= position && position < cue.to);
            let waits = shown.complete
                || left > PLENTY && shown.at.elapsed() < RELOAD
                || left > URGENT && visible;
            if waits {
                if track["selected"] != Value::Bool(true) {
                    let _ = self.player.mpv().set("sid", track["id"].clone());
                }
                return;
            }
        }
        if self.script.progress.stretches().is_empty() {
            return;
        }
        let folder = self.file.parent().map_or(Ok(()), fs::create_dir_all);
        if folder
            .and_then(|()| fs::write(&self.file, srt(self.script.cues())))
            .is_err()
        {
            return;
        }
        let mpv = self.player.mpv();
        let result = match track {
            Some(track) => mpv.command(json!(["sub-reload", track["id"]])),
            None => mpv.command(json!(["sub-add", self.file, "select"])),
        };
        if result.is_ok() {
            self.shown = Some(Shown {
                progress: self.script.progress.clone(),
                at: Instant::now(),
                complete: true,
            });
        }
    }

    /// The subtitles in mpv. Gone after another file was loaded.
    fn track(&self) -> Option<Value> {
        let tracks = self.player.mpv().get("track-list").ok()?;
        let file = self.file.to_str()?;
        tracks
            .as_array()?
            .iter()
            .find(|track| track["external-filename"] == file)
            .cloned()
    }

    fn tell(&mut self, event: Event) {
        if self.last_event != Some(Event::Failed) && self.last_event.replace(event) != Some(event) {
            (self.on_event)(event);
        }
    }

    fn save(&mut self) {
        // Without it the work is only done again next time.
        let _ = self.store.save(&self.script);
        self.saved = Instant::now();
        self.changed = false;
    }
}
