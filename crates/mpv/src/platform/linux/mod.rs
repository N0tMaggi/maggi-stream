mod awake;
pub mod display;
mod install;
mod pipe;
mod process;

pub use awake::KeepAwake;
pub use install::find_mpv;
pub use pipe::Pipe;
pub use process::ChildProcess;

use crate::config::MpvConfig;
use crate::error::{Error, Result};

/// X11 has no HDR, and older versions of mpv refuse the value `auto`.
pub const UNUSED_OPTIONS: &[&str] = &["target-colorspace-hint"];

/// Ways to draw the video, the best one first. The last two run on the CPU and
/// are only for computers without a usable graphics driver.
pub const OUTPUTS: &[&[&str]] = &[
    &["--gpu-api=vulkan", "--gpu-context=x11vk"],
    &["--gpu-api=opengl", "--gpu-context=x11egl"],
    &["--gpu-api=vulkan", "--gpu-context=x11vk", "--gpu-sw=yes"],
    &["--gpu-api=opengl", "--gpu-context=x11egl", "--gpu-sw=yes"],
];

const ARGUMENTS: [&str; 3] = [
    // The old name of `load-console`.
    "--load-osd-console=no",
    // VA-API, NVDEC or Vulkan Video, whatever works. Otherwise the CPU decodes.
    "--hwdec=auto-safe",
    // Opens the output at once, so that a missing driver shows before a film starts.
    "--force-window=immediate",
];

pub fn start(config: &MpvConfig, mut arguments: Vec<String>) -> Result<(ChildProcess, Pipe)> {
    let (pipe, socket) = Pipe::pair()?;
    arguments.extend(ARGUMENTS.map(str::to_owned));
    install::keep_known(&config.executable, &mut arguments)?;
    let process =
        ChildProcess::spawn(&config.executable, arguments, socket).map_err(Error::Spawn)?;
    Ok((process, pipe))
}

pub fn output_works(has_output: impl FnOnce() -> bool) -> bool {
    has_output()
}
