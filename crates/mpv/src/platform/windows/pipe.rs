//! Client side of a duplex named pipe.
//!
//! `std::fs::File` opens pipes for synchronous I/O, where a pending read blocks
//! every write on the same handle. Overlapped I/O lets one thread wait for
//! events while others send commands.

use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;

use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, OPEN_EXISTING, ReadFile, SECURITY_IDENTIFICATION,
    SECURITY_SQOS_PRESENT, WriteFile,
};
use windows_sys::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::CreateEventW;

pub struct Pipe {
    handle: OwnedHandle,
}

impl Pipe {
    pub fn connect(path: &str) -> io::Result<Self> {
        let wide: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
        // SAFETY: `wide` is a NUL-terminated string that outlives the call.
        let raw = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                ptr::null(),
                OPEN_EXISTING,
                // The server may identify us but not act with our rights.
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                ptr::null_mut(),
            )
        };
        if raw == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is a valid handle that nobody else owns.
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        Ok(Self { handle })
    }

    /// Returns 0 once the other side has closed the pipe.
    pub fn read(&self, buffer: &mut [u8]) -> io::Result<usize> {
        let length = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        let result = self.overlapped(|handle, state| {
            // SAFETY: `overlapped` waits for completion, so buffer and state outlive the read.
            unsafe { ReadFile(handle, buffer.as_mut_ptr(), length, ptr::null_mut(), state) }
        });
        match result {
            Err(e) if e.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) => Ok(0),
            other => other,
        }
    }

    pub fn write_all(&self, mut data: &[u8]) -> io::Result<()> {
        while !data.is_empty() {
            let length = u32::try_from(data.len()).unwrap_or(u32::MAX);
            let written = self.overlapped(|handle, state| {
                // SAFETY: `overlapped` waits for completion, so data and state outlive the write.
                unsafe { WriteFile(handle, data.as_ptr(), length, ptr::null_mut(), state) }
            })?;
            if written == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            data = &data[written..];
        }
        Ok(())
    }

    fn overlapped(&self, start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> i32) -> io::Result<usize> {
        // SAFETY: plain call without pointers that need to stay valid.
        let event = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `event` was just created and is owned here.
        let event = unsafe { OwnedHandle::from_raw_handle(event) };
        let handle = self.handle.as_raw_handle();
        let mut state = OVERLAPPED {
            hEvent: event.as_raw_handle(),
            ..Default::default()
        };

        if start(handle, &mut state) == 0 {
            // SAFETY: reads the calling thread's last error.
            let error = unsafe { GetLastError() };
            if error != ERROR_IO_PENDING {
                return Err(io::Error::from_raw_os_error(error as i32));
            }
        }
        let mut transferred = 0;
        // SAFETY: `state` belongs to an operation on `handle`; the call blocks until it is done.
        if unsafe { GetOverlappedResult(handle, &state, &mut transferred, 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(transferred as usize)
    }
}
