use std::error::Error;
use std::path::PathBuf;

use tauri::{AppHandle, Manager, WebviewWindow, WebviewWindowBuilder, Window, Wry};

use crate::error::{CommandError, Result};

/// Form in which WebView2 shows custom schemes.
pub const MEDIA_ORIGIN: &str = "http://media.localhost";
/// Scheme and host of the bundled page.
pub const PAGE_ORIGIN: (&str, &str) = ("http", "tauri.localhost");

pub fn prepare_process() -> std::result::Result<(), Box<dyn Error>> {
    Ok(())
}

pub fn window_options<'a, M: Manager<Wry>>(
    builder: WebviewWindowBuilder<'a, Wry, M>,
) -> WebviewWindowBuilder<'a, Wry, M> {
    builder
}

pub fn prepare_window(_window: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}

pub fn window_id(window: &Window) -> Option<isize> {
    window.hwnd().ok().map(|handle| handle.0 as isize)
}

/// The mpv that comes with the app.
pub fn mpv(app: &AppHandle) -> Result<PathBuf> {
    let path = app.path().resource_dir()?.join("mpv.exe");
    if !path.is_file() {
        return Err(CommandError::new(
            "unknown",
            "mpv.exe is missing. Reinstall maggi-stream.",
        ));
    }
    // Tauri returns a verbatim path (\\?\C:\...), which is not needed here.
    let text = path.to_string_lossy();
    Ok(text
        .strip_prefix(r"\\?\")
        .map_or_else(|| path.clone(), PathBuf::from))
}
