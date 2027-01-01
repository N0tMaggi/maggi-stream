//! Work away from the window thread. A job returns a closure that is run on the
//! window thread with the whole app at hand.

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::Duration;

use crate::app::App;
use crate::ui::wake;

pub type Job = Box<dyn FnOnce(&mut App) + Send>;

/// Enough for TLS and JSON. Only what is used takes memory.
const STACK: usize = 512 * 1024;

/// Reaches the window thread from any other thread.
#[derive(Clone)]
pub struct Remote {
    jobs: Sender<Job>,
    window: isize,
}

impl Remote {
    pub fn new(jobs: Sender<Job>, window: isize) -> Self {
        Self { jobs, window }
    }

    pub fn post(&self, job: impl FnOnce(&mut App) + Send + 'static) {
        // Fails only while the app ends.
        if self.jobs.send(Box::new(job)).is_ok() {
            wake(self.window);
        }
    }

    /// Runs `work` on a thread of its own and hands the result to `done`.
    pub fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut App, T) + Send + 'static,
    ) {
        let remote = self.clone();
        spawn("work", move || {
            let result = work();
            remote.post(move |app| done(app, result));
        });
    }
}

pub fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    let thread = thread::Builder::new()
        .name(name.into())
        .stack_size(STACK)
        .spawn(work);
    // Without threads there is no memory left either, nothing sensible can follow.
    debug_assert!(thread.is_ok());
}

type Task<T> = Box<dyn FnOnce(&T) + Send>;

/// Owns a `T` on a thread of its own and works through tasks for it in order.
/// Dropping the worker lets it finish what is waiting.
pub struct Worker<T> {
    tasks: Arc<Sender<Task<T>>>,
}

/// Reaches a worker from any thread without keeping it alive.
pub struct Link<T>(Weak<Sender<Task<T>>>);

impl<T: 'static> Worker<T> {
    /// `create` reports a failure itself. `ended` runs after `T` is dropped.
    pub fn start(
        name: &str,
        create: impl FnOnce() -> Option<T> + Send + 'static,
        ended: impl FnOnce() + Send + 'static,
    ) -> Self {
        let (tasks, inbox) = mpsc::channel::<Task<T>>();
        spawn(name, move || {
            if let Some(owned) = create() {
                for task in inbox {
                    task(&owned);
                }
            }
            ended();
        });
        Self {
            tasks: Arc::new(tasks),
        }
    }

    pub fn run(&self, task: impl FnOnce(&T) + Send + 'static) {
        // Fails only when `create` has failed, which has been reported then.
        let _ = self.tasks.send(Box::new(task));
    }

    pub fn link(&self) -> Link<T> {
        Link(Arc::downgrade(&self.tasks))
    }
}

impl<T: 'static> Link<T> {
    /// Does nothing once the worker is gone.
    pub fn run(&self, task: impl FnOnce(&T) + Send + 'static) {
        if let Some(tasks) = self.0.upgrade() {
            let _ = tasks.send(Box::new(task));
        }
    }

    /// Waits for the answer, but not longer than `patience`.
    pub fn ask<A: Send + 'static>(
        &self,
        question: impl FnOnce(&T) -> A + Send + 'static,
        patience: Duration,
    ) -> Option<A> {
        let (sender, answer) = mpsc::sync_channel(1);
        self.run(move |owned| {
            // Nobody waits any more when it took too long.
            let _ = sender.try_send(question(owned));
        });
        answer.recv_timeout(patience).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worker_finishes_its_tasks_in_order() {
        let (sender, results) = mpsc::channel();
        let ended = sender.clone();
        let worker = Worker::start(
            "test",
            || Some(5),
            move || {
                let _ = ended.send(-1);
            },
        );
        for factor in 1..=3 {
            let sender = sender.clone();
            worker.run(move |value: &i32| {
                let _ = sender.send(value * factor);
            });
        }
        drop((worker, sender));
        assert_eq!(results.iter().collect::<Vec<_>>(), [5, 10, 15, -1]);
    }

    #[test]
    fn a_link_does_not_keep_its_worker_alive() {
        let (ended, end) = mpsc::channel::<()>();
        let worker = Worker::start("test", || Some(5), move || drop(ended));
        let link = worker.link();
        let patience = Duration::from_secs(5);
        assert_eq!(link.ask(|value| value * 2, patience), Some(10));
        drop(worker);
        assert_eq!(
            end.recv_timeout(patience),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        assert_eq!(link.ask(|value| value * 2, patience), None);
    }

    #[test]
    fn a_link_does_not_wait_for_a_busy_worker() {
        let worker = Worker::start("test", || Some(5), || {});
        let (sender, busy) = mpsc::channel::<()>();
        worker.run(move |_| {
            // Ends when the other side is dropped.
            let _ = busy.recv();
        });
        assert_eq!(worker.link().ask(|value| *value, Duration::ZERO), None);
        drop(sender);
    }
}
