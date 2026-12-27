//! Media keys of keyboards and headsets, and the media controls that Windows shows next to
//! the volume. They work while another window is in front. Windows only so far, on other
//! systems [`MediaKeys::new`] returns `None`.

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "none.rs")]
mod platform;

pub use platform::MediaKeys;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKey {
    Play,
    Pause,
    Next,
    Previous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Playback {
    Playing,
    Paused,
    /// Between two titles.
    Changing,
}

/// What the system shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NowPlaying {
    pub title: String,
    /// The series of an episode, otherwise empty.
    pub subtitle: String,
    /// Whether there is something to go on to. The key for the previous title always works.
    pub next: bool,
}
