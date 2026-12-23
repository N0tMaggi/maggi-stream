use serde::Deserialize;
use tauri::WebviewWindow;

use crate::error::Result;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Minimize,
    ToggleMaximize,
    Close,
    /// Moves the window until the mouse button is released.
    Drag,
}

#[tauri::command]
pub fn window_action(window: WebviewWindow, action: Action) -> Result<()> {
    match action {
        Action::Minimize => window.minimize(),
        Action::ToggleMaximize if window.is_maximized()? => window.unmaximize(),
        Action::ToggleMaximize => window.maximize(),
        Action::Close => window.close(),
        Action::Drag => window.start_dragging(),
    }?;
    Ok(())
}

#[tauri::command]
pub fn window_maximized(window: WebviewWindow) -> Result<bool> {
    Ok(window.is_maximized()?)
}

#[tauri::command(async)]
pub fn set_fullscreen(window: WebviewWindow, fullscreen: bool) -> Result<()> {
    window.set_fullscreen(fullscreen)?;
    Ok(())
}
