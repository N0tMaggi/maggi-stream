//! Runs mpv as a separate, embedded process and controls it over a private
//! connection: a named pipe on Windows, a pair of sockets on Linux.
//!
//! Use [`Player`] for playback with state tracking and picture enhancement.
//! [`Mpv`] is the thin typed layer underneath.

mod client;
mod config;
pub mod enhance;
mod error;
mod ipc;
mod platform;
mod player;
mod redact;

pub use client::{Mpv, MpvEvent, Stats, Track, TrackKind};
pub use config::{MemoryProfile, MpvConfig};
pub use error::{Error, Result};
#[cfg(windows)]
pub use platform::ChildProcess;
pub use platform::display;
#[cfg(target_os = "linux")]
pub use platform::find_mpv;
pub use player::{LoadRequest, Player, PlayerEvent, PlayerState, Status, SubtitleChoice};
