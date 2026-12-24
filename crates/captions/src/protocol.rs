//! What the app and its helper process tell each other: one JSON object per line.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::cues::Cue;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    De,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::De => "de",
            Self::En => "en",
        }
    }
}

/// The first line for the helper. Travels over its standard input, because the headers
/// hold the token and other programs can read the command line.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub mpv: PathBuf,
    /// For what mpv stores.
    pub cache: PathBuf,
    pub user_agent: String,
    pub model: PathBuf,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    /// Place among the audio tracks inside the file.
    pub audio: Option<usize>,
    /// The track has a center channel, where films keep the dialogue.
    pub center: bool,
    /// `None` when the file does not say. The helper then listens for it.
    pub spoken: Option<Language>,
    pub target: Language,
    pub position: f64,
    pub duration: f64,
    /// Stretches that are done already, in seconds.
    pub covered: Vec<(f64, f64)>,
}

/// Every further line for the helper.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Position {
    pub position: f64,
}

/// What the helper answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Answer {
    /// Everything said between `from` and `to`.
    Done { from: f64, to: f64, cues: Vec<Cue> },
    /// The helper gives up.
    Failed { message: String },
}
