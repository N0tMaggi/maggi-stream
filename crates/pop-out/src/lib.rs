//! A small window for the film that stays in front of everything else, with the few
//! controls it needs. The window mpv draws into moves over as it is, so the film goes on
//! without loading again. Windows only so far, on other systems [`PopOut::open`] returns
//! `None`.

#[cfg_attr(not(windows), allow(dead_code))]
mod layout;
#[cfg(windows)]
mod paint;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "none.rs")]
mod platform;

use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;

pub use platform::PopOut;

pub const AVAILABLE: bool = cfg!(windows);

/// What somebody has done in the window.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    TogglePlay,
    Skip {
        seconds: f64,
    },
    Seek {
        seconds: f64,
    },
    Louder {
        change: f64,
    },
    ToggleMute,
    Next,
    /// The film goes back into the app.
    Return,
    /// The film ends.
    Close,
    /// The window has another size, or is on another monitor.
    Moved,
}

/// What the window shows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct View {
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    /// Width by height of the film, once known.
    pub aspect: Option<f64>,
    /// Whether an episode follows.
    pub next: bool,
}

/// Keeps the view of one player. Can be changed from any thread, also without a window.
#[derive(Debug, Clone, Default)]
pub struct Screen(Arc<Mutex<Inner>>);

#[derive(Debug, Default)]
struct Inner {
    view: View,
    window: Option<isize>,
}

impl Screen {
    pub fn update(&self, change: impl FnOnce(&mut View)) {
        let mut inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let before = inner.view;
        change(&mut inner.view);
        if inner.view != before
            && let Some(window) = inner.window
        {
            platform::view_changed(window);
        }
    }

    pub fn view(&self) -> View {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).view
    }

    #[cfg(windows)]
    fn attach(&self, window: Option<isize>) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).window = window;
    }
}
