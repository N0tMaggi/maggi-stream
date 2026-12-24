//! Client side of the control connection.
//!
//! It is a pair of connected sockets, mpv inherits its end. Nothing appears in the
//! file system, so no other program can connect. mpv quits when our end closes,
//! which the kernel also does after a crash.

use std::io::{self, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;

pub struct Pipe(UnixStream);

impl Pipe {
    /// Our end and the one for mpv.
    pub fn pair() -> io::Result<(Self, OwnedFd)> {
        let (ours, theirs) = UnixStream::pair()?;
        Ok((Self(ours), theirs.into()))
    }

    /// Returns 0 once the other side has closed the connection.
    pub fn read(&self, buffer: &mut [u8]) -> io::Result<usize> {
        loop {
            match (&self.0).read(buffer) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                other => return other,
            }
        }
    }

    pub fn write_all(&self, data: &[u8]) -> io::Result<()> {
        (&self.0).write_all(data)
    }
}
