//! Episodes that are loaded before they are played. The page never learns where they are.

use maggi_preload::{Preloader, Status};
use tauri::State;

/// The page keeps the settings, so it sends them once it has started.
#[tauri::command(async)]
pub fn configure_preload(preloader: State<'_, Preloader>, limit_bytes: u64, episodes: usize) {
    preloader.configure(limit_bytes, episodes.min(3));
}

#[tauri::command(async)]
pub fn preload_status(preloader: State<'_, Preloader>) -> Status {
    preloader.status()
}

#[tauri::command(async)]
pub fn preload_season(preloader: State<'_, Preloader>, series_id: String, season_id: String) {
    preloader.load_season(&series_id, &season_id);
}

#[tauri::command(async)]
pub fn remove_preloaded_season(preloader: State<'_, Preloader>, season_id: String) {
    preloader.remove_season(&season_id);
}

#[tauri::command(async)]
pub fn clear_preloaded(preloader: State<'_, Preloader>) {
    preloader.clear();
}
