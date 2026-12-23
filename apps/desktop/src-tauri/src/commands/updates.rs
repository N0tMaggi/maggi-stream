use maggi_updates::{Updates, Version};
use tauri::State;

use crate::error::Result;

/// Returns a newer version. Without `manual` it asks at most once a day, never
/// fails and leaves out a dismissed version.
#[tauri::command(async)]
pub fn check_for_update(updates: State<'_, Updates>, manual: bool) -> Result<Option<Version>> {
    if manual {
        Ok(updates.check()?)
    } else {
        Ok(updates.refresh())
    }
}

#[tauri::command(async)]
pub fn dismiss_update(updates: State<'_, Updates>) {
    updates.dismiss();
}

/// Takes no address: the page can only open the release that was found.
/// Not `async`, so that it runs on the window thread.
#[tauri::command]
pub fn open_update_page(updates: State<'_, Updates>) -> Result<()> {
    Ok(updates.open_page()?)
}
