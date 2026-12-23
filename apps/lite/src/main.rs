#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod format;
mod gfx;
mod images;
mod jobs;
mod menu;
mod pages;
mod picture;
mod player;
mod session;
mod settings;
mod text;
mod ui;

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

pub const NAME: &str = "maggi-stream Lite";

fn main() -> windows::core::Result<()> {
    // SAFETY: first call on this thread. COM stays until the process ends.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    ui::window::run(NAME, app::App::new)
}
