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

pub const NAME: &str = "maggi-stream Lite";

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    ui::run(NAME, app::App::new)
}
