//! Subtitles made from the sound of the film. None of these takes an address or a path.

use maggi_preload::Preloader;
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};

use crate::captions::{CaptionEvent, CaptionFilm, CaptionHost, ModelState};
use crate::error::Result;
use crate::player::{PlayerHost, mpv_paths};
use crate::session::SessionState;

/// `None` when subtitles from sound are not possible on this computer.
#[tauri::command(async)]
pub fn caption_model(captions: State<'_, CaptionHost>) -> Option<ModelState> {
    captions.model()
}

/// Ends when everything is stored and verified. Reports every new percent.
#[tauri::command(async)]
pub fn download_caption_model(
    captions: State<'_, CaptionHost>,
    percent: Channel<u8>,
) -> Result<()> {
    // Sending fails only when the page is gone.
    captions.download(|value| drop(percent.send(value)))
}

/// What has arrived stays for the next attempt.
#[tauri::command(async)]
pub fn cancel_caption_model(captions: State<'_, CaptionHost>) {
    captions.cancel();
}

#[tauri::command(async)]
pub fn remove_caption_model(captions: State<'_, CaptionHost>) -> Result<()> {
    captions.remove()
}

/// Makes subtitles for the loaded film, or stops with `None`.
#[tauri::command(async)]
#[expect(
    clippy::too_many_arguments,
    reason = "most of them are the state of the app"
)]
pub fn player_captions(
    window: WebviewWindow,
    host: State<'_, PlayerHost>,
    session: State<'_, SessionState>,
    captions: State<'_, CaptionHost>,
    preloader: State<'_, Preloader>,
    id: u32,
    film: Option<CaptionFilm>,
    events: Channel<CaptionEvent>,
) -> Result<()> {
    // Both would write to the same track.
    host.set_captions(id, None);
    if let Some(film) = film {
        let file = preloader.on_screen(&film.item_id, &film.version_id);
        let running = captions.start(
            &session.signed_in()?,
            film,
            file,
            host.get(id)?,
            mpv_paths(&window)?,
            move |event| drop(events.send(event)),
        )?;
        host.set_captions(id, Some(running));
    }
    Ok(())
}
