//! Work away from the window thread. A job returns a closure that is run on the
//! window thread with the whole app at hand.

use std::sync::mpsc::{self, Sender};
use std::thread;

use crate::app::App;
use crate::ui::window;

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
            window::wake(self.window);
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
    tasks: Sender<Task<T>>,
}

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
        Self { tasks }
    }

    pub fn run(&self, task: impl FnOnce(&T) + Send + 'static) {
        // Fails only when `create` has failed, which has been reported then.
        let _ = self.tasks.send(Box::new(task));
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
}
