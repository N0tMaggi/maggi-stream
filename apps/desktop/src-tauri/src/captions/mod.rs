//! Subtitles made from the sound of the film. Only on Windows so far, elsewhere the
//! same names say that it is not possible.

use serde::{Deserialize, Serialize};

#[cfg(not(windows))]
mod none;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use none::*;
#[cfg(windows)]
pub use windows::*;

/// The files the speech engine needs.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ModelState {
    pub installed: bool,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum CaptionEvent {
    Working,
    Ready,
    Failed,
}

/// What the page knows about the film. Matches `CaptionFilm` in `src/captions.ts`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct CaptionFilm {
    pub item_id: String,
    pub version_id: String,
    /// Place among the audio tracks inside the file, `null` for the default.
    pub audio: Option<usize>,
    /// The track has a center channel.
    pub center: bool,
    /// `null` when the file does not say.
    pub spoken: Option<Language>,
    pub language: Language,
    pub duration_seconds: f64,
}
