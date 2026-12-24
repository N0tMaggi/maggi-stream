use std::io;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

/// Child process that ends together with this process, even if this process
/// crashes and the child hangs.
pub struct ChildProcess {
    child: Child,
    /// Lets the thread that started the process end.
    _starter: Sender<()>,
}

impl ChildProcess {
    /// The process gets `socket` as its control connection.
    pub fn spawn(
        executable: &Path,
        mut arguments: Vec<String>,
        socket: OwnedFd,
    ) -> io::Result<Self> {
        let descriptor = socket.as_raw_fd();
        arguments.push(format!("--input-ipc-client=fd://{descriptor}"));
        let mut command = Command::new(executable);
        command
            .args(arguments)
            .env_remove("MPV_HOME")
            // Otherwise mpv opens a Wayland window of its own instead of using ours.
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let parent = std::process::id();
        // SAFETY: only system calls that are allowed between fork and exec.
        unsafe {
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0
                    || libc::fcntl(descriptor, libc::F_SETFD, 0) != 0
                {
                    return Err(io::Error::last_os_error());
                }
                // The parent may have died before the first call.
                if libc::getppid() as u32 != parent {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
                Ok(())
            });
        }

        // The kernel ends the child with the thread that started it, not with the
        // process. This thread therefore stays as long as the child is needed.
        let (starter, dropped) = mpsc::channel::<()>();
        let (result, started) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("mpv-process".into())
            .stack_size(128 * 1024)
            .spawn(move || {
                let child = command.spawn();
                drop(socket);
                let _ = result.send(child);
                let _ = dropped.recv();
            })?;
        let child = started
            .recv()
            .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))??;
        Ok(Self {
            child,
            _starter: starter,
        })
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn has_exited(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    /// Gives the process a moment to leave on its own, then ends it.
    pub fn finish(&mut self, patience: Duration) {
        let deadline = Instant::now() + patience;
        while !self.has_exited() {
            if Instant::now() >= deadline {
                let _ = self.child.kill();
                let _ = self.child.wait();
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}
