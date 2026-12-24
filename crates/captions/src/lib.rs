//! Subtitles from the sound of a film, made on this computer.
//!
//! The recognition runs in a helper process: the app starts itself again with
//! [`WORKER_ARGUMENT`]. A crash in there does not touch the film, and the memory of the
//! model is free again as soon as the subtitles are switched off.
#![cfg(windows)]

mod cues;
mod engine;
mod error;
mod host;
mod model;
mod phrases;
mod progress;
mod protocol;
mod sound;
mod store;
mod worker;

pub use error::{Error, Problem, Result};
pub use host::{Captions, Event, Film};
pub use model::Model;
pub use protocol::Language;
pub use worker::run as run_worker;

/// First argument of the helper process.
pub const WORKER_ARGUMENT: &str = "--captions-worker";

/// Whether this processor has what the speech engine is built for.
pub fn supported() -> bool {
    is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("fma")
        && is_x86_feature_detected!("f16c")
        && is_x86_feature_detected!("bmi2")
}
