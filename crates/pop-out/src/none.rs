use std::path::PathBuf;

use crate::{Event, Screen};

/// Cannot exist on this system.
pub enum PopOut {}

impl PopOut {
    pub fn open(
        _video: isize,
        _screen: &Screen,
        _title: &str,
        _memory: PathBuf,
        _on_event: impl Fn(Event) + 'static,
    ) -> Option<Self> {
        None
    }

    pub fn id(&self) -> isize {
        match *self {}
    }

    pub fn size(&self) -> (u32, u32) {
        match *self {}
    }
}

pub fn view_changed(_window: isize) {}

/// Like on Windows, where dropping it moves the film back.
impl Drop for PopOut {
    fn drop(&mut self) {}
}
