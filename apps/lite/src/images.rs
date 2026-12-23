//! Posters: loaded when they come into view, decoded at the size they are shown
//! in, kept in a cache with a fixed limit.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use maggi_jellyfin::{Client, Image, ImageKind, ItemKind, MediaItem};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use crate::app::App;
use crate::gfx::{Pixels, Rect, decode_cover};
use crate::jobs::{Remote, spawn};
use crate::ui::{Frame, theme};

/// About three screens of posters at 100 % scale.
const CACHE_BYTES: usize = 12 << 20;
const LOADERS: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    item: String,
    tag: String,
    /// Jellyfin's name of the image type.
    kind: &'static str,
    width: u32,
    height: u32,
}

enum Entry {
    Ready {
        pixels: Pixels,
        used: u64,
    },
    /// Not asked for again until the cache is emptied.
    Failed,
}

/// Belongs to the window thread. What a paint misses is requested afterwards.
#[derive(Default)]
pub struct Images {
    entries: HashMap<Key, Entry>,
    missing: Vec<Key>,
    clock: u64,
    queue: Option<Arc<Queue>>,
    /// Results of an older session or size are thrown away.
    generation: u64,
}

struct Queue {
    client: Client,
    remote: Remote,
    generation: u64,
    state: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Default)]
struct Waiting {
    wanted: Vec<Key>,
    /// Until the picture has arrived in the cache.
    loading: HashSet<Key>,
    closed: bool,
}

impl Images {
    /// Starts the loaders. They end with [`Self::clear`].
    pub fn open(&mut self, client: Client, remote: Remote) {
        self.clear();
        let queue = Arc::new(Queue {
            client,
            remote,
            generation: self.generation,
            state: Mutex::default(),
            changed: Condvar::new(),
        });
        for _ in 0..LOADERS {
            let queue = Arc::clone(&queue);
            spawn("images", move || queue.work());
        }
        self.queue = Some(queue);
    }

    /// Frees all pictures and ends the loaders.
    pub fn clear(&mut self) {
        self.generation += 1;
        self.entries = HashMap::new();
        self.missing = Vec::new();
        if let Some(queue) = self.queue.take() {
            queue.lock().closed = true;
            queue.changed.notify_all();
        }
    }

    pub fn begin_paint(&mut self) {
        self.clock += 1;
        self.missing.clear();
    }

    /// Requests what the last paint has missed and forgets older wishes: what
    /// has been scrolled away again is not loaded at all.
    pub fn end_paint(&mut self) {
        let Some(queue) = &self.queue else { return };
        let mut state = queue.lock();
        self.missing.retain(|key| !state.loading.contains(key));
        // The loaders take the last one first.
        self.missing.reverse();
        std::mem::swap(&mut state.wanted, &mut self.missing);
        let work = !state.wanted.is_empty();
        drop(state);
        if work {
            queue.changed.notify_all();
        }
    }

    fn store(&mut self, generation: u64, key: Key, pixels: Option<Pixels>) {
        if generation != self.generation {
            return;
        }
        if let Some(queue) = &self.queue {
            queue.lock().loading.remove(&key);
        }
        let entry = pixels.map_or(Entry::Failed, |pixels| Entry::Ready {
            pixels,
            used: self.clock,
        });
        self.entries.insert(key, entry);
        self.shrink();
    }

    fn shrink(&mut self) {
        let size = |entry: &Entry| match entry {
            Entry::Ready { pixels, .. } => pixels.data.len(),
            Entry::Failed => 0,
        };
        let mut total: usize = self.entries.values().map(size).sum();
        while total > CACHE_BYTES {
            let oldest = self
                .entries
                .iter()
                .filter_map(|(key, entry)| match entry {
                    // What is on screen stays, even if it exceeds the limit.
                    Entry::Ready { used, .. } if *used < self.clock => Some((*used, key)),
                    _ => None,
                })
                .min_by_key(|(used, _)| *used)
                .map(|(_, key)| key.clone());
            let Some(entry) = oldest.and_then(|key| self.entries.remove(&key)) else {
                break;
            };
            total -= size(&entry);
        }
    }

    fn get(&mut self, key: Key) -> Option<&Pixels> {
        match self.entries.entry(key) {
            std::collections::hash_map::Entry::Occupied(entry) => match entry.into_mut() {
                Entry::Ready { pixels, used } => {
                    *used = self.clock;
                    Some(pixels)
                }
                Entry::Failed => None,
            },
            std::collections::hash_map::Entry::Vacant(entry) => {
                self.missing.push(entry.into_key());
                None
            }
        }
    }
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next(&self) -> Option<Key> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(key) = state.wanted.pop() {
                state.loading.insert(key.clone());
                return Some(key);
            }
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn work(&self) {
        // SAFETY: matched by `CoUninitialize` below, after the last COM object.
        if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
            return;
        }
        while let Some(key) = self.next() {
            let image = Image {
                item_id: key.item.clone(),
                tag: key.tag.clone(),
            };
            // The server limits the width only, a poster also has to be high enough.
            let width = key.width.max(key.height * 2 / 3);
            let pixels = self
                .client
                .image(&image, key.kind, width)
                .ok()
                .and_then(|data| decode_cover(&data, key.width, key.height).ok());
            let generation = self.generation;
            self.remote.post(move |app: &mut App| {
                app.images.store(generation, key, pixels);
                app.redraw();
            });
        }
        // SAFETY: see above.
        unsafe { CoUninitialize() };
    }
}

/// The first of `kinds` that the title has, with Jellyfin's name for it.
fn choose<'a>(item: &'a MediaItem, kinds: &[ImageKind]) -> Option<(&'a Image, &'static str)> {
    kinds.iter().find_map(|kind| {
        let image = item.images.get(*kind)?;
        let name = match kind {
            ImageKind::Poster => "Primary",
            // The primary picture of an episode is a still.
            ImageKind::Thumb if item.kind == ItemKind::Episode && image.item_id == item.id => {
                "Primary"
            }
            ImageKind::Thumb => "Thumb",
            ImageKind::Backdrop => "Backdrop",
            ImageKind::Logo => "Logo",
        };
        Some((image, name))
    })
}

impl Frame<'_> {
    /// Draws the first of `kinds` that exists, or a quiet area until it is there.
    pub fn picture(&mut self, item: &MediaItem, kinds: &[ImageKind], rect: Rect, radius: f32) {
        // Without room there is no reason to load it.
        if self.visible(rect).is_empty() {
            return;
        }
        let pixels = choose(item, kinds).and_then(|(image, kind)| {
            self.images.get(Key {
                item: image.item_id.clone(),
                tag: image.tag.clone(),
                kind,
                width: (rect.w * self.scale).round() as u32,
                height: (rect.h * self.scale).round() as u32,
            })
        });
        match pixels {
            Some(pixels) => {
                // Fails only without memory, the area stays empty then.
                let _ = self.canvas.image(pixels, rect, radius);
            }
            None => self.canvas.fill_round(rect, radius, theme::SURFACE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(item: &str) -> Key {
        Key {
            item: item.into(),
            tag: "t".into(),
            kind: "Primary",
            width: 1024,
            height: 1024,
        }
    }

    fn pixels() -> Option<Pixels> {
        Some(Pixels {
            width: 1024,
            height: 1024,
            data: vec![0; 4 << 20].into_boxed_slice(),
        })
    }

    #[test]
    fn drops_the_oldest_pictures_first() {
        let mut images = Images::default();
        for name in ["a", "b", "c", "d"] {
            images.begin_paint();
            images.store(0, key(name), pixels());
        }
        assert!(images.get(key("a")).is_none());
        for name in ["b", "c", "d"] {
            assert!(images.get(key(name)).is_some(), "{name}");
        }
    }

    #[test]
    fn keeps_what_is_on_screen_and_ignores_old_answers() {
        let mut images = Images::default();
        images.begin_paint();
        for name in ["a", "b", "c", "d"] {
            images.store(0, key(name), pixels());
        }
        assert!(images.get(key("a")).is_some());
        images.clear();
        images.store(0, key("a"), pixels());
        assert!(images.get(key("a")).is_none());
    }

    #[test]
    fn failed_pictures_are_not_requested_again() {
        let mut images = Images::default();
        images.begin_paint();
        images.store(0, key("a"), None);
        assert!(images.get(key("a")).is_none());
        assert!(images.missing.is_empty());
        assert!(images.get(key("b")).is_none());
        assert_eq!(images.missing.len(), 1);
    }
}
