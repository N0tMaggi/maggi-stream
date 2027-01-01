//! Watching together. The films of a group are moved by `crate::together`, the page only
//! says what somebody wants.

use maggi_together::{Event, Group, Request, Status, Together};
use tauri::State;
use tauri::ipc::Channel;

use crate::error::Result;
use crate::together::GroupPage;

/// Replaces the listener from before a reload. Returns how things are now.
#[tauri::command(async)]
pub fn together_events(
    together: State<'_, Together>,
    page: State<'_, GroupPage>,
    events: Channel<Event>,
) -> Status {
    page.listen(events);
    together.status()
}

#[tauri::command(async)]
pub fn together_groups(together: State<'_, Together>) -> Result<Vec<Group>> {
    Ok(together.groups()?)
}

#[tauri::command(async)]
pub fn create_group(together: State<'_, Together>, name: String) -> Result<()> {
    Ok(together.create(&name)?)
}

#[tauri::command(async)]
pub fn join_group(together: State<'_, Together>, id: String) -> Result<()> {
    Ok(together.join(&id)?)
}

#[tauri::command(async)]
pub fn leave_group(together: State<'_, Together>) {
    together.leave();
}

#[tauri::command(async)]
pub fn group_request(together: State<'_, Together>, request: Request) {
    together.request(request);
}

/// The page could not get what the player needs for a title, so the player never hears of it.
#[tauri::command(async)]
pub fn give_up_title(together: State<'_, Together>) {
    together.detach();
}
