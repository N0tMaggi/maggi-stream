//! The helper process: listens to the film a little ahead of the picture.

use std::io::{self, BufRead, BufReader, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crate::cues::cues;
use crate::engine::{Listener, RATE};
use crate::error::{Error, Result};
use crate::model::Model;
use crate::phrases::{Span, group, settle};
use crate::progress::Progress;
use crate::protocol::{Answer, Job, Position};
use crate::sound::Sound;

/// Seconds of subtitles in store. Beyond that the processor gets a rest.
const AHEAD: f64 = 300.0;
/// Goes on once the store has shrunk to this.
const LOW: f64 = 120.0;
/// Seconds of sound per step. Short at first, so that something shows up soon.
const FIRST_STEP: f64 = 3.0;
const STEP: f64 = 10.0;
/// Starts a little earlier, the first word may already have begun.
const LEAD: f64 = 1.0;
/// Sound before a phrase that is kept.
const KEEP: usize = RATE / 2;
/// The end of the film as the server states it is only roughly right.
const END: f64 = 2.0;
/// Attempts after a lost connection, and the seconds between them.
const ATTEMPTS: u32 = 5;
const REST: u64 = 5;
/// An end this many seconds before the end is doubtful.
const TOO_EARLY: f64 = 60.0;

/// Works until the app closes the standard input.
pub fn run() -> Result<()> {
    let mut lines = BufReader::new(io::stdin()).lines();
    let first = lines
        .next()
        .ok_or_else(|| Error::Helper(io::ErrorKind::UnexpectedEof.into()))?
        .map_err(Error::Helper)?;
    let job: Job = serde_json::from_str(&first).map_err(|e| Error::Helper(e.into()))?;
    let (sender, positions) = mpsc::channel();
    thread::spawn(move || {
        for line in lines.map_while(io::Result::ok) {
            if let Ok(Position { position }) = serde_json::from_str(&line)
                && sender.send(position).is_err()
            {
                return;
            }
        }
    });
    let result = Worker::new(job, positions).and_then(Worker::work);
    if let Err(error) = &result {
        let _ = answer(&Answer::Failed {
            message: error.to_string(),
        });
    }
    result
}

fn answer(answer: &Answer) -> Result<()> {
    let mut line = serde_json::to_string(answer).map_err(|e| Error::Helper(e.into()))?;
    line.push('\n');
    let mut output = io::stdout().lock();
    output
        .write_all(line.as_bytes())
        .and_then(|()| output.flush())
        .map_err(Error::Helper)
}

struct Worker {
    listener: Listener,
    progress: Progress,
    positions: Receiver<f64>,
    position: f64,
    center: bool,
    /// Sound has arrived at least once, so the choice of the channel is right.
    heard: bool,
    /// Lost connections since then.
    failures: u32,
    /// The app is gone.
    closed: bool,
    job: Job,
}

/// Why a stretch has ended.
enum Stop {
    /// The film is over, up to the end of the sound.
    End,
    /// Something else is more urgent now.
    Elsewhere,
}

impl Worker {
    fn new(job: Job, positions: Receiver<f64>) -> Result<Self> {
        Ok(Self {
            listener: Listener::load(&Model::new(job.model.clone()), job.spoken, job.target)?,
            progress: Progress::new(&job.covered),
            positions,
            position: job.position,
            center: job.center,
            heard: false,
            failures: 0,
            closed: false,
            job,
        })
    }

    fn work(mut self) -> Result<()> {
        let mut wanted = AHEAD;
        while !self.closed {
            self.update();
            let start = self.progress.next_gap(self.position);
            let finished = self.job.duration > 0.0 && start > self.job.duration - END;
            if finished || start - self.position > wanted {
                wanted = LOW;
                self.wait();
                continue;
            }
            wanted = AHEAD;
            let stop = match self.stretch(start) {
                Err(Error::Sound(_)) if self.failures < ATTEMPTS => {
                    self.failures += 1;
                    self.rest();
                    continue;
                }
                stop => stop?,
            };
            if let Stop::End = stop {
                let reached = self.progress.next_gap(start);
                let early = self.job.duration - reached > TOO_EARLY;
                // A lost connection looks like the end as well. Only when nothing more
                // comes from there, it is the end, whatever the server says.
                if !early || reached < start + 1.0 {
                    self.job.duration = reached;
                }
            }
        }
        Ok(())
    }

    /// Takes the newest position without waiting.
    fn update(&mut self) {
        loop {
            match self.positions.try_recv() {
                Ok(position) => self.position = position,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.closed = true;
                    return;
                }
            }
        }
    }

    /// Gives the server a moment.
    fn rest(&mut self) {
        let end = Instant::now() + Duration::from_secs(REST);
        while !self.closed && Instant::now() < end {
            thread::sleep(Duration::from_millis(100));
            self.update();
        }
    }

    fn wait(&mut self) {
        match self.positions.recv_timeout(Duration::from_secs(5)) {
            Ok(position) => self.position = position,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => self.closed = true,
        }
    }

    /// Listens from `start` on, until something else is more urgent.
    fn stretch(&mut self, start: f64) -> Result<Stop> {
        let mut base = (start - LEAD).max(0.0);
        let mut sound = Sound::open(&self.job, base, self.center)?;
        let mut buffer = Vec::new();
        let mut done = start;
        let mut step = FIRST_STEP;
        loop {
            let more = match sound.read(&mut buffer, step) {
                Ok(more) => {
                    if !buffer.is_empty() {
                        self.heard = true;
                        self.failures = 0;
                    }
                    more
                }
                Err(_) if self.center && !self.heard => {
                    // Perhaps this file has no center channel after all.
                    self.center = false;
                    return Ok(Stop::Elsewhere);
                }
                Err(error) => return Err(error),
            };
            let speech = self.listener.speech(&buffer)?;
            let settled = if more {
                buffer.len().saturating_sub(settle(RATE))
            } else {
                buffer.len()
            };
            let mut open = settled;
            for phrase in group(&speech, RATE) {
                let (Some(&(from, _)), Some(&(_, to))) = (phrase.first(), phrase.last()) else {
                    continue;
                };
                if to > settled {
                    open = open.min(from);
                    break;
                }
                let end = base + seconds(to);
                if end <= done {
                    continue;
                }
                let text = self.listener.words(&buffer[from..to])?;
                self.done(done, end, &text, &phrase, base)?;
                done = end;
                step = STEP;
                if !self.is_urgent(done) {
                    return Ok(Stop::Elsewhere);
                }
            }
            let quiet = base + seconds(open);
            if quiet > done {
                self.done(done, quiet, "", &[], base)?;
                done = quiet;
            }
            if !more {
                return Ok(Stop::End);
            }
            if !self.is_urgent(done) {
                return Ok(Stop::Elsewhere);
            }
            let over = open.saturating_sub(KEEP);
            buffer.drain(..over);
            base += seconds(over);
        }
    }

    fn done(&mut self, from: f64, to: f64, text: &str, speech: &[Span], base: f64) -> Result<()> {
        self.progress.add(from, to);
        let speech: Vec<_> = speech
            .iter()
            .map(|&(from, to)| (base + seconds(from), base + seconds(to)))
            .collect();
        answer(&Answer::Done {
            from,
            to,
            cues: cues(text, &speech),
        })
    }

    /// Whether the film needs what comes after `done` next.
    fn is_urgent(&mut self, done: f64) -> bool {
        self.update();
        let next = self.progress.next_gap(self.position);
        !self.closed && (next - done).abs() < 0.1 && done - self.position < AHEAD
    }
}

fn seconds(samples: usize) -> f64 {
    samples as f64 / RATE as f64
}
