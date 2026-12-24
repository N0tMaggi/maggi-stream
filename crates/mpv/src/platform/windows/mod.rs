pub mod display;
mod pipe;
mod process;

use std::thread;
use std::time::{Duration, Instant};

pub use pipe::Pipe;
pub use process::ChildProcess;

use crate::config::MpvConfig;
use crate::error::{Error, Result};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Settings of the picture plan that make no sense here.
pub const UNUSED_OPTIONS: &[&str] = &[];

/// Ways to draw the video, the best one first.
pub const OUTPUTS: &[&[&str]] = &[&["--gpu-api=d3d11", "--hwdec=d3d11va"]];

/// mpv itself keeps the screen on.
pub struct KeepAwake;

impl KeepAwake {
    pub fn new() -> Self {
        Self
    }

    pub fn set(&self, _active: bool) {}
}

pub fn start(config: &MpvConfig, mut arguments: Vec<String>) -> Result<(ChildProcess, Pipe)> {
    let path = random_pipe_path()?;
    arguments.push(format!("--input-ipc-server={path}"));
    if let Some(adapter) = &config.adapter {
        arguments.push(format!("--d3d11-adapter={adapter}"));
    }
    let mut process = ChildProcess::spawn(&config.executable, &arguments).map_err(Error::Spawn)?;
    let pipe = connect(&path, &mut process)?;
    Ok((process, pipe))
}

/// Direct3D 11 is always there. Problems show up with the first film.
pub fn output_works(_: impl FnOnce() -> bool) -> bool {
    true
}

fn random_pipe_path() -> Result<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| Error::Io(e.into()))?;
    let name: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!(r"\\.\pipe\maggi-stream-{name}"))
}

fn connect(path: &str, process: &mut ChildProcess) -> Result<Pipe> {
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    loop {
        if let Ok(pipe) = Pipe::connect(path) {
            return Ok(pipe);
        }
        if process.has_exited() {
            return Err(Error::Closed);
        }
        if Instant::now() >= deadline {
            return Err(Error::ConnectTimeout);
        }
        thread::sleep(Duration::from_millis(15));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipe_names_differ() {
        assert_ne!(random_pipe_path().unwrap(), random_pipe_path().unwrap());
    }
}
