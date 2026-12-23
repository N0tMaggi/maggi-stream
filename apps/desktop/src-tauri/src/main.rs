#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod commands;
mod error;
mod media_protocol;
mod player;
mod routes;
mod session;
mod surface;

fn main() {
    if let Err(error) = app::run() {
        eprintln!("maggi-stream could not start: {error}");
        std::process::exit(1);
    }
}
