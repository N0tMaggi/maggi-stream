//! Runs mpv as a separate, embedded process and controls it over a named pipe.
//!
//! Use [`Player`] for playback with state tracking and picture enhancement.
//! [`Mpv`] is the thin typed layer underneath.

mod client;
mod config;
pub mod display;
pub mod enhance;
mod error;
mod ipc;
mod pipe;
mod player;
mod process;
mod redact;

pub use client::{Mpv, MpvEvent, Stats, Track, TrackKind};
pub use config::{MemoryProfile, MpvConfig};
pub use error::{Error, Result};
pub use player::{LoadRequest, Player, PlayerEvent, PlayerState, Status, SubtitleChoice};
