//! None of these takes an address, a path or a version: the page can only act on the
//! release that was found.

use maggi_updates::{Updates, Version};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};

use crate::error::Result;
use crate::player::PlayerHost;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewVersion {
    version: Version,
    /// False for a portable copy.
    can_install: bool,
}

/// Without `manual` it asks at most once a day, never fails and leaves out a
/// dismissed version.
#[tauri::command(async)]
pub fn check_for_update(updates: State<'_, Updates>, manual: bool) -> Result<Option<NewVersion>> {
    let version = if manual {
        updates.check()?
    } else {
        updates.refresh()
    };
    Ok(version.map(|version| NewVersion {
        version,
        can_install: updates.can_install(),
    }))
}

#[tauri::command(async)]
pub fn dismiss_update(updates: State<'_, Updates>) {
    updates.dismiss();
}

/// Not `async`, so that it runs on the window thread.
#[tauri::command]
pub fn open_update_page(updates: State<'_, Updates>) -> Result<()> {
    Ok(updates.open_page()?)
}

/// Ends when the setup is stored and verified. Reports every new percent.
#[tauri::command(async)]
pub fn download_update(updates: State<'_, Updates>, percent: Channel<u8>) -> Result<()> {
    // Sending fails only when the page is gone.
    Ok(updates.download(|value| drop(percent.send(value)))?)
}

#[tauri::command(async)]
pub fn cancel_update(updates: State<'_, Updates>) {
    updates.cancel();
}

/// Starts the downloaded setup and closes the app. Does nothing and returns false
/// while a film is open.
#[tauri::command(async)]
pub fn install_update(
    window: WebviewWindow,
    updates: State<'_, Updates>,
    player: State<'_, PlayerHost>,
) -> Result<bool> {
    if player.is_open() {
        return Ok(false);
    }
    updates.install()?;
    window.close()?;
    Ok(true)
}
