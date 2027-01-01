//! Calls the app from a thread of its own, which exists only while there is something to say.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::Event;

type Listener = dyn Fn(Event) + Send + Sync;

#[derive(Clone)]
pub struct Events {
    listener: Arc<Listener>,
    queue: Arc<Mutex<Queue>>,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Event>,
    running: bool,
}

impl Events {
    pub fn new(listener: impl Fn(Event) + Send + Sync + 'static) -> Self {
        Self {
            listener: Arc::new(listener),
            queue: Arc::default(),
        }
    }

    pub fn send(&self, event: Event) {
        let mut queue = lock(&self.queue);
        queue.waiting.push_back(event);
        if queue.running {
            return;
        }
        let events = self.clone();
        let started = thread::Builder::new()
            .name("together-events".into())
            .spawn(move || events.deliver());
        queue.running = started.is_ok();
    }

    /// Drops what the app has not heard yet, so that it opens nothing after leaving.
    pub fn forget(&self) {
        lock(&self.queue).waiting.clear();
    }

    fn deliver(&self) {
        loop {
            let event = {
                let mut queue = lock(&self.queue);
                let event = queue.waiting.pop_front();
                queue.running = event.is_some();
                event
            };
            match event {
                Some(event) => (self.listener)(event),
                None => return,
            }
        }
    }
}

/// A panic of another thread does not make the data here wrong.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
