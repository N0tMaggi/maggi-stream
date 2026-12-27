use std::path::PathBuf;
use std::sync::Arc;

use maggi_jellyfin::Client;
use maggi_mpv::Player;
use serde::Deserialize;

use super::{CaptionEvent, CaptionFilm, ModelState};
use crate::error::{CommandError, Result};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    De,
    En,
}

/// Never made here. Holds the player like the real one, so it is dropped the same way.
#[allow(dead_code)]
pub struct Captions(Arc<Player>);

pub struct CaptionHost;

/// Whether this process was only started to make subtitles.
pub fn run_helper() -> bool {
    false
}

fn impossible<T>() -> Result<T> {
    Err(CommandError::new(
        "forbidden",
        "Subtitles from sound are not possible here.",
    ))
}

impl CaptionHost {
    pub fn new(_data: PathBuf) -> Self {
        Self
    }

    pub fn model(&self) -> Option<ModelState> {
        None
    }

    pub fn download(&self, _on_percent: impl FnMut(u8)) -> Result<()> {
        impossible()
    }

    pub fn cancel(&self) {}

    pub fn remove(&self) -> Result<()> {
        impossible()
    }

    pub fn start(
        &self,
        _client: &Client,
        _film: CaptionFilm,
        _file: Option<PathBuf>,
        _player: Arc<Player>,
        _mpv: (PathBuf, PathBuf),
        _on_event: impl Fn(CaptionEvent) + Send + 'static,
    ) -> Result<Captions> {
        impossible()
    }
}
