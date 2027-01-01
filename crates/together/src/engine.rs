//! The threads of an app that is in a group: one decides and moves the film, one listens to
//! the server, one sends, one compares the clocks. They end when the app leaves.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use maggi_jellyfin::{Client, Error, Socket, SyncPlayCall};

use crate::clock::Sample;
use crate::events::lock;
use crate::group::{Goal, Input, Job, Membership, Output};
use crate::message::{self, Message};
use crate::{Attached, Problem, Shared, episodes};

/// Nothing can interrupt the reading, so this is also how long leaving may take.
const READ_WAIT: Duration = Duration::from_millis(100);
/// The server answers every sign of life and ends the connection after a minute without.
const SIGN_OF_LIFE: Duration = Duration::from_secs(10);
const SILENCE: Duration = Duration::from_secs(30);
const FIRST_PAUSE: Duration = Duration::from_millis(500);
const LONGEST_PAUSE: Duration = Duration::from_secs(15);
/// Going to the next title this late could hit another one.
const TOO_LATE: Duration = Duration::from_secs(2);
/// A connection that lasted this long was fine.
const STABLE: Duration = Duration::from_secs(20);

const QUICK_SAMPLES: u32 = 5;
const QUICK: Duration = Duration::from_secs(1);
const CALM: Duration = Duration::from_secs(30);
const AFTER_FAILURE: Duration = Duration::from_secs(5);
/// Longer than any request takes.
const LAST_ANSWER: Duration = Duration::from_secs(35);

/// Waiting for a message wakes up to 16 ms late on Windows, sleeping is exact.
const COARSE: Duration = Duration::from_millis(20);
const FINE: Duration = Duration::from_millis(2);

pub enum Mail {
    Input(Input),
    Leave,
}

/// Something that happens once, or a call to hurry up.
#[derive(Default)]
pub struct Bell {
    state: Mutex<(bool, u64)>,
    changed: Condvar,
}

impl Bell {
    pub fn finish(&self) {
        lock(&self.state).0 = true;
        self.changed.notify_all();
    }

    fn ring(&self) {
        lock(&self.state).1 += 1;
        self.changed.notify_all();
    }

    fn is_finished(&self) -> bool {
        lock(&self.state).0
    }

    /// True once it is finished.
    pub fn wait(&self, time: Duration) -> bool {
        let waited = self
            .changed
            .wait_timeout_while(lock(&self.state), time, |now| !now.0);
        waited.unwrap_or_else(PoisonError::into_inner).0.0
    }

    /// Also returns when it rings, or has rung since the last time. `heard` counts that.
    fn listen(&self, heard: &mut u64, time: Duration) -> bool {
        let waited = self
            .changed
            .wait_timeout_while(lock(&self.state), time, |now| !now.0 && now.1 == *heard);
        let state = waited.unwrap_or_else(PoisonError::into_inner).0;
        *heard = state.1;
        state.0
    }
}

pub struct Session {
    pub id: u64,
    pub mail: Sender<Mail>,
    /// Finished when the server knows that this app has left.
    pub gone: Arc<Bell>,
}

/// Between the thread that sends and the one that leaves.
#[derive(Default)]
struct Sending {
    /// Nothing more is sent.
    stop: Bell,
    /// The last answer has arrived.
    done: Bell,
    /// A call is on its way that brings this app into a group.
    enters: AtomicBool,
}

struct Engine {
    id: u64,
    client: Client,
    shared: Arc<Shared>,
    membership: Membership,
    started: Instant,
    jobs: Sender<(Instant, Job)>,
    sending: Arc<Sending>,
    stop: Arc<Bell>,
    socket_closed: Arc<Bell>,
    entered: Option<Sender<Result<(), Problem>>>,
}

/// The answer arrives once the app is in the group, or cannot be.
pub fn start(
    id: u64,
    client: Client,
    goal: Goal,
    shared: Arc<Shared>,
    film: Option<Attached>,
) -> std::io::Result<(Session, Receiver<Result<(), Problem>>)> {
    let (mail, inbox) = channel();
    let (jobs, todo) = channel();
    let (entered, answer) = channel();
    let (stop, gone) = (Arc::<Bell>::default(), Arc::<Bell>::default());
    let socket_closed = Arc::<Bell>::default();
    let sending = Arc::<Sending>::default();
    let user = client
        .session()
        .map_or(String::new(), |session| session.user.name.clone());
    let started = Instant::now();

    let mut engine = Engine {
        id,
        client: client.clone(),
        shared,
        membership: Membership::new(goal, &user, system_time()),
        started,
        jobs,
        sending: Arc::clone(&sending),
        stop: Arc::clone(&stop),
        socket_closed: Arc::clone(&socket_closed),
        entered: Some(entered),
    };
    if let Some(Attached { item, film, status }) = film {
        let membership = &mut engine.membership;
        membership.handle(0, Input::Attach { item, film });
        membership.handle(0, Input::Film(status));
    }

    let threads = || -> std::io::Result<()> {
        let (to, api) = (mail.clone(), client.clone());
        spawn("together-send", move || {
            send(&api, &todo, &to, &sending);
            sending.done.finish();
        })?;
        let (to, api, bell) = (mail.clone(), client.clone(), Arc::clone(&stop));
        spawn("together-clock", move || compare(&api, started, &to, &bell))?;
        let (to, bell) = (mail.clone(), Arc::clone(&stop));
        spawn("together-socket", move || {
            stay_connected(&client, &to, &bell);
            socket_closed.finish();
        })?;
        let end = Arc::clone(&gone);
        spawn("together", move || {
            engine.run(&inbox);
            end.finish();
        })
    };
    if let Err(error) = threads() {
        stop.finish();
        return Err(error);
    }
    Ok((Session { id, mail, gone }, answer))
}

fn spawn(name: &str, run: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    let thread = thread::Builder::new().name(name.into());
    thread.spawn(run).map(drop)
}

/// In ticks since 1970.
fn system_time() -> i64 {
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    time.map_or(0, in_ticks)
}

fn in_ticks(time: Duration) -> i64 {
    i64::try_from(time.as_nanos() / 100).unwrap_or(i64::MAX)
}

impl Engine {
    fn run(mut self, inbox: &Receiver<Mail>) {
        loop {
            let wake = self.membership.wake(self.local());
            let due = self.started + Duration::from_micros(wake.at.max(0) as u64 / 10);
            let output = match receive(inbox, due, wake.exact) {
                Ok(Mail::Input(input)) => self.membership.handle(self.local(), input),
                Err(RecvTimeoutError::Timeout) => self.membership.tick(self.local()),
                Ok(Mail::Leave) | Err(RecvTimeoutError::Disconnected) => break,
            };
            if self.pass_on(output) {
                break;
            }
        }
        self.leave();
    }

    fn local(&self) -> i64 {
        in_ticks(self.started.elapsed())
    }

    /// True when the group is over.
    fn pass_on(&mut self, output: Vec<Output>) -> bool {
        // First, so that the app knows the group when the rest arrives.
        self.shared.publish(self.id, &self.membership.status());
        for output in output {
            match output {
                Output::Job(job) => drop(self.jobs.send((Instant::now(), job))),
                Output::Event(event) => self.shared.event(self.id, event),
                Output::Entered => {
                    if let Some(entered) = self.entered.take() {
                        let _ = entered.send(Ok(()));
                    }
                }
                Output::Over(problem) => {
                    match self.entered.take() {
                        // Whoever is waiting for the group gets to know it there.
                        Some(entered) => {
                            self.shared.over(self.id, None);
                            let _ = entered.send(Err(problem));
                        }
                        None => self.shared.over(self.id, Some(problem)),
                    }
                    return true;
                }
            }
        }
        false
    }

    fn leave(mut self) {
        self.membership.release();
        drop(self.entered.take());
        // Not through the queue, where an older call may still be waiting for its answer.
        self.sending.stop.finish();
        let enters = self.sending.enters.load(Ordering::SeqCst);
        if self.membership.has_asked_to_join() {
            let _ = self.client.sync_play(&SyncPlayCall::Leave);
        }
        if enters {
            // It may have arrived after the one that leaves.
            self.sending.done.wait(LAST_ANSWER);
            let _ = self.client.sync_play(&SyncPlayCall::Leave);
        }
        self.stop.finish();
        self.socket_closed.wait(Duration::from_secs(1));
    }
}

fn receive(inbox: &Receiver<Mail>, due: Instant, exact: bool) -> Result<Mail, RecvTimeoutError> {
    loop {
        let left = due.saturating_duration_since(Instant::now());
        if !exact || left > COARSE {
            let wait = if exact { left - COARSE } else { left };
            match inbox.recv_timeout(wait) {
                Err(RecvTimeoutError::Timeout) if exact => continue,
                other => return other,
            }
        }
        match inbox.try_recv() {
            Ok(mail) => return Ok(mail),
            Err(TryRecvError::Disconnected) => return Err(RecvTimeoutError::Disconnected),
            Err(TryRecvError::Empty) if left.is_zero() => return Err(RecvTimeoutError::Timeout),
            Err(TryRecvError::Empty) => thread::sleep(left.min(FINE)),
        }
    }
}

// --- Sending ---

/// The next one. Jumps are left out if there is a later one: a key that is held down makes them
/// faster than a slow server can answer.
fn next_job(
    todo: &Receiver<(Instant, Job)>,
    waiting: &mut VecDeque<(Instant, Job)>,
) -> Option<(Instant, Job)> {
    let is_jump = |job: &Job| {
        matches!(
            job,
            Job::Call {
                call: SyncPlayCall::Seek(_),
                ..
            }
        )
    };
    loop {
        if waiting.is_empty() {
            waiting.push_back(todo.recv().ok()?);
        }
        waiting.extend(todo.try_iter());
        let next = waiting.pop_front()?;
        if !is_jump(&next.1) || !waiting.iter().any(|(_, job)| is_jump(job)) {
            return Some(next);
        }
    }
}

fn send(client: &Client, todo: &Receiver<(Instant, Job)>, mail: &Sender<Mail>, sending: &Sending) {
    let stop = &sending.stop;
    let mut waiting = VecDeque::new();
    while let Some((since, job)) = next_job(todo, &mut waiting) {
        let enters = matches!(
            job,
            Job::Call {
                call: SyncPlayCall::Create(_) | SyncPlayCall::Join(_),
                ..
            }
        );
        // Before the look at `stop`, so that whoever stops this sees it.
        sending.enters.store(enters, Ordering::SeqCst);
        if stop.is_finished() {
            return;
        }
        let input = match &job {
            Job::Call {
                call: SyncPlayCall::Next(_) | SyncPlayCall::Previous(_),
                ..
            } if since.elapsed() > TOO_LATE => {
                Input::Done(job, Err(Error::Unreachable("too slow".into())))
            }
            Job::Call { call, .. } => Input::Done(job.clone(), client.sync_play(call)),
            Job::Open { item, start, alone } => {
                let items = if *alone {
                    Ok(vec![item.clone()])
                } else {
                    episodes::queue(client, item)
                };
                if stop.is_finished() {
                    return;
                }
                let (item, start) = (item.clone(), *start);
                let alone = items.as_ref().is_ok_and(|items| items.len() == 1);
                let result =
                    items.and_then(|items| client.sync_play(&SyncPlayCall::Queue { items, start }));
                Input::Done(Job::Open { item, start, alone }, result)
            }
            Job::Look => match client.sync_play_groups() {
                Ok(groups) => Input::Groups(groups),
                Err(error) => Input::Done(job, Err(error)),
            },
        };
        sending.enters.store(false, Ordering::SeqCst);
        if stop.is_finished() || mail.send(Mail::Input(input)).is_err() {
            return;
        }
    }
}

// --- The clock ---

/// Measures often after connecting, rarely later.
fn compare(client: &Client, started: Instant, mail: &Sender<Mail>, stop: &Bell) {
    let mut quick = QUICK_SAMPLES;
    let mut heard = 0;
    let now = || in_ticks(started.elapsed());
    loop {
        let asked = now();
        let answer = client.server_time();
        let arrived = now();
        let failed = answer.is_err();
        if let Ok((received, answered)) = answer {
            let sample = Sample {
                asked,
                received,
                answered,
                arrived,
            };
            if mail.send(Mail::Input(Input::Clock(sample))).is_err() {
                return;
            }
        }
        let pause = if failed {
            AFTER_FAILURE
        } else {
            quick = quick.saturating_sub(1);
            if quick > 0 { QUICK } else { CALM }
        };
        let before = heard;
        if stop.listen(&mut heard, pause) {
            return;
        }
        // There is a new connection, maybe after the computer was asleep.
        if heard != before {
            quick = QUICK_SAMPLES;
        }
    }
}

// --- Listening ---

fn stay_connected(client: &Client, mail: &Sender<Mail>, stop: &Bell) {
    let mut pause = FIRST_PAUSE;
    let mut connected_before = false;
    while !stop.is_finished() {
        let opened = Instant::now();
        let error = match client.open_socket() {
            Ok(mut socket) => {
                if std::mem::replace(&mut connected_before, true) {
                    stop.ring();
                }
                let end = match mail.send(Mail::Input(Input::Connected)) {
                    Ok(()) => listen(&mut socket, mail, stop),
                    Err(_) => None,
                };
                socket.close();
                let Some(error) = end else {
                    return;
                };
                error
            }
            Err(error) => error,
        };
        if mail.send(Mail::Input(Input::Disconnected(error))).is_err() {
            return;
        }
        if opened.elapsed() > STABLE {
            pause = FIRST_PAUSE;
        }
        if stop.wait(pause) {
            return;
        }
        pause = (pause * 2).min(LONGEST_PAUSE);
    }
}

/// Why the connection ended, `None` when it is no longer needed.
fn listen(socket: &mut Socket, mail: &Sender<Mail>, stop: &Bell) -> Option<Error> {
    let mut interval = SIGN_OF_LIFE;
    let (mut heard, mut sent) = (Instant::now(), None::<Instant>);
    while !stop.is_finished() {
        if sent.is_none_or(|sent| sent.elapsed() >= interval) {
            let sign = r#"{"MessageType":"KeepAlive"}"#.to_owned();
            if let Err(error) = socket.send(sign) {
                return Some(error);
            }
            sent = Some(Instant::now());
        }
        match socket.read(READ_WAIT) {
            Ok(Some(text)) => {
                heard = Instant::now();
                match message::parse(&text) {
                    Some(Message::KeepAlive { seconds }) => {
                        interval = Duration::from_secs((seconds / 3).max(1)).min(SIGN_OF_LIFE);
                    }
                    Some(message) => mail.send(Mail::Input(Input::Message(message))).ok()?,
                    None => {}
                }
            }
            Ok(None) if heard.elapsed() > SILENCE => {
                return Some(Error::Unreachable("the server is silent".into()));
            }
            Ok(None) => {}
            Err(error) => return Some(error),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_is_never_missed() {
        let (bell, mut heard) = (Bell::default(), 0);
        bell.ring();
        let started = Instant::now();
        assert!(!bell.listen(&mut heard, Duration::from_secs(5)));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(!bell.listen(&mut heard, Duration::from_millis(1)));
        bell.finish();
        assert!(bell.listen(&mut heard, Duration::from_secs(5)));
    }

    #[test]
    fn only_the_last_jump_is_sent() {
        let (to, todo) = channel();
        let calls = [
            SyncPlayCall::Seek(1),
            SyncPlayCall::Pause,
            SyncPlayCall::Seek(2),
            SyncPlayCall::Seek(3),
            SyncPlayCall::Unpause,
        ];
        for call in calls {
            let job = Job::Call { call, asked: true };
            to.send((Instant::now(), job)).unwrap();
        }
        drop(to);
        let mut waiting = VecDeque::new();
        let sent = std::iter::from_fn(|| next_job(&todo, &mut waiting));
        let sent: Vec<_> = sent
            .map(|(_, job)| match job {
                Job::Call { call, .. } => call,
                _ => panic!(),
            })
            .collect();
        let left = [
            SyncPlayCall::Pause,
            SyncPlayCall::Seek(3),
            SyncPlayCall::Unpause,
        ];
        assert_eq!(sent, left);
    }
}
