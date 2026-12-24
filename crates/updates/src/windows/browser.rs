use std::ptr;

use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_sys::w;

use crate::{Error, Result};

/// Opens a web address in the default browser. Not public: the shell also starts programs.
pub fn open(address: &str) -> Result<()> {
    let address: Vec<u16> = address.encode_utf16().chain([0]).collect();
    // SAFETY: Both texts end with a zero and live until the call returns.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            w!("open"),
            address.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // Everything up to 32 is an error code.
    if result as isize > 32 {
        Ok(())
    } else {
        Err(Error::NoBrowser)
    }
}
