#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod captions;
mod commands;
mod error;
mod media_protocol;
mod platform;
mod player;
mod routes;
mod session;
mod surface;
mod together;

fn main() {
    if captions::run_helper() {
        return;
    }
    let started = platform::prepare_process().and_then(|()| Ok(app::run()?));
    if let Err(error) = started {
        eprintln!("maggi-stream could not start: {error}");
        std::process::exit(1);
    }
}
