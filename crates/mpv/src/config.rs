use std::path::PathBuf;

/// How much of the stream mpv may keep in memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryProfile {
    /// Read-ahead cache in bytes.
    pub forward_bytes: u64,
    /// Already played data that is kept for seeking back.
    pub back_bytes: u64,
    /// Fewer decoder threads and swapchain buffers.
    pub reduced_buffers: bool,
}

impl MemoryProfile {
    pub const STANDARD: Self = Self {
        forward_bytes: 128 << 20,
        back_bytes: 32 << 20,
        reduced_buffers: false,
    };
    pub const LOW: Self = Self {
        forward_bytes: 24 << 20,
        back_bytes: 4 << 20,
        reduced_buffers: true,
    };
}

#[derive(Debug, Clone)]
pub struct MpvConfig {
    pub executable: PathBuf,
    /// Window the video is embedded into: a window handle on Windows, the id of an
    /// X11 window on Linux. `None` opens mpv's own window.
    pub window: Option<isize>,
    /// Generated shaders and mpv's shader cache go here.
    pub cache_dir: PathBuf,
    pub memory: MemoryProfile,
    /// Direct3D adapter name prefix, only used on Windows, see [`crate::display::nvidia_adapter`].
    pub adapter: Option<String>,
    pub user_agent: String,
    /// Verbose mpv log. For tests only: loading with headers is refused while set.
    pub log_file: Option<PathBuf>,
    /// Come last, so they win over everything else.
    pub extra: Vec<String>,
}

impl MpvConfig {
    pub fn new(executable: impl Into<PathBuf>, cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            executable: executable.into(),
            window: None,
            cache_dir: cache_dir.into(),
            memory: MemoryProfile::STANDARD,
            adapter: None,
            user_agent: concat!("maggi-stream/", env!("CARGO_PKG_VERSION")).to_owned(),
            log_file: None,
            extra: Vec::new(),
        }
    }

    pub(crate) fn arguments(&self) -> Vec<String> {
        let mut args: Vec<String> = [
            // Nothing from the user's own mpv setup, no scripts, no downloads.
            "--config=no",
            "--load-scripts=no",
            "--load-auto-profiles=no",
            "--load-commands=no",
            "--load-console=no",
            "--load-context-menu=no",
            "--load-positioning=no",
            "--load-select=no",
            "--load-stats-overlay=no",
            "--osc=no",
            "--ytdl=no",
            "--access-references=no",
            "--autoload-files=no",
            "--save-watch-history=no",
            "--resume-playback=no",
            // The application owns all input.
            "--input-default-bindings=no",
            "--input-builtin-bindings=no",
            "--input-builtin-dragging=no",
            "--input-builtin-drag-and-drop=no",
            "--input-vo-keyboard=no",
            "--input-cursor=no",
            "--input-cursor-passthrough=yes",
            "--input-media-keys=no",
            "--media-controls=no",
            "--cursor-autohide=no",
            "--terminal=no",
            "--osd-level=0",
            "--osd-bar=no",
            // Playback.
            "--idle=yes",
            "--keep-open=yes",
            "--vo=gpu-next",
            "--background-color=#000000",
            "--tls-verify=yes",
            "--network-timeout=20",
            "--cache=yes",
        ]
        .map(str::to_owned)
        .into();

        args.push(format!("--user-agent={}", self.user_agent));
        args.push(format!("--demuxer-max-bytes={}", self.memory.forward_bytes));
        args.push(format!(
            "--demuxer-max-back-bytes={}",
            self.memory.back_bytes
        ));
        args.push(format!(
            "--gpu-shader-cache-dir={}",
            self.cache_dir.join("shader-cache").display()
        ));
        if self.memory.reduced_buffers {
            args.extend(
                [
                    "--demuxer-donate-buffer=no",
                    "--vd-lavc-threads=4",
                    "--swapchain-depth=1",
                    "--audio-buffer=0.1",
                ]
                .map(str::to_owned),
            );
        }
        if let Some(window) = self.window {
            args.push(format!("--wid={window}"));
        }
        if let Some(log) = &self.log_file {
            args.push(format!("--log-file={}", log.display()));
        }
        args.extend(self.extra.iter().cloned());
        args
    }
}
