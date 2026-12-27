use std::env;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use maggi_captions::{Event, Film, Model, WORKER_ARGUMENT};
use maggi_jellyfin::Client;
use maggi_mpv::Player;

use super::{CaptionEvent, CaptionFilm, ModelState};
use crate::error::{CommandError, Result};
use crate::player::headers;
use crate::routes::{RouteKind, allowed};

pub use maggi_captions::{Captions, Language};

/// Lives in Tauri's state: the model on disk and finished subtitles.
pub struct CaptionHost {
    model: Model,
    /// Finished subtitles.
    folder: PathBuf,
    cancelled: AtomicBool,
    /// Held during a download, so that there is only one.
    download: Mutex<()>,
}

/// Whether this process was only started to make subtitles. The work is done then.
pub fn run_helper() -> bool {
    let is_helper = env::args_os().nth(1).is_some_and(|a| a == WORKER_ARGUMENT);
    if is_helper && let Err(error) = maggi_captions::run_worker() {
        eprintln!("subtitles from sound: {error}");
    }
    is_helper
}

impl CaptionHost {
    /// `data` is the local folder of the app.
    pub fn new(data: PathBuf) -> Self {
        Self {
            model: Model::new(data.join("speech-model")),
            folder: data.join("captions"),
            cancelled: AtomicBool::new(false),
            download: Mutex::new(()),
        }
    }

    /// `None` when this processor is too old.
    pub fn model(&self) -> Option<ModelState> {
        maggi_captions::supported().then(|| ModelState {
            installed: self.model.is_installed(),
            bytes: Model::size(),
        })
    }

    pub fn download(&self, on_percent: impl FnMut(u8)) -> Result<()> {
        let _only = self.download.lock().unwrap_or_else(PoisonError::into_inner);
        self.cancelled.store(false, Ordering::Relaxed);
        Ok(self.model.download(&self.cancelled, on_percent)?)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn remove(&self) -> Result<()> {
        self.cancel();
        let _only = self.download.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(self.model.remove()?)
    }

    /// `file` is the film, if it is on this computer. `mpv` is the program and its cache
    /// folder.
    pub fn start(
        &self,
        client: &Client,
        film: CaptionFilm,
        file: Option<PathBuf>,
        player: Arc<Player>,
        mpv: (PathBuf, PathBuf),
        on_event: impl Fn(CaptionEvent) + Send + 'static,
    ) -> Result<Captions> {
        let path = format!("/Videos/{}/stream", film.item_id);
        if allowed("GET", &path) != Some(RouteKind::Media) {
            return Err(CommandError::new("forbidden", "This is not a film."));
        }
        // Always the original file: a second converted stream would cost the server
        // much, and could end the one on screen.
        let query = [("static", "true"), ("mediaSourceId", &film.version_id)]
            .map(|(name, value)| (name.to_owned(), value.to_owned()));
        let source = Film {
            name: format!(
                "{}\n{}\n{}\n{:?}\n{:?}\n{:.0}",
                client.server(),
                film.item_id,
                film.version_id,
                film.audio,
                film.spoken,
                film.duration_seconds
            ),
            url: file.map_or_else(
                || client.url(&path, &query),
                |file| file.to_string_lossy().into_owned(),
            ),
            headers: headers(client),
            audio: film.audio,
            center: film.center,
            spoken: film.spoken,
            duration: film.duration_seconds,
        };
        Ok(Captions::start(
            source,
            film.language,
            &self.model,
            &self.folder,
            mpv,
            player,
            move |event| {
                on_event(match event {
                    Event::Working => CaptionEvent::Working,
                    Event::Ready => CaptionEvent::Ready,
                    Event::Failed => CaptionEvent::Failed,
                });
            },
        )?)
    }
}
