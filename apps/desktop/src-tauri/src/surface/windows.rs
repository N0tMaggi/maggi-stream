//! Native window for the video, below the webview.
//!
//! The main window has two children: this one at the bottom and the webview on
//! top of it. mpv draws into a window of its own inside this one. The webview
//! has a transparent background, so the page decides where the video shows.
//! It must not have `WS_CLIPSIBLINGS`: Windows would cut off everything below the
//! webview, transparent or not. Because the surface follows the main window in Rust, resizing does not wait
//! for the page.

use std::ptr;
use std::sync::Once;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BLACK_BRUSH, GetStockObject, MONITOR_DEFAULTTONEAREST, MonitorFromWindow,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, HWND_BOTTOM, IsIconic,
    RegisterClassW, SW_SHOWNA, SWP_NOACTIVATE, SetWindowPos, ShowWindow, WNDCLASSW, WS_CHILD,
    WS_CLIPCHILDREN, WS_EX_NOPARENTNOTIFY,
};

use super::{Insets, place};

const CLASS: [u16; 13] = {
    let name = b"MaggiSurface\0";
    let mut wide = [0; 13];
    let mut i = 0;
    while i < name.len() {
        wide[i] = name[i] as u16;
        i += 1;
    }
    wide
};

/// The size until the main window has one. mpv ends with an error when it has to draw into
/// nothing, which happens when a film starts while the window is minimised.
const FIRST_SIZE: (i32, i32) = (1280, 720);

/// Must be created, moved and dropped on the main thread.
pub struct Surface {
    window: isize,
    parent: isize,
    insets: Insets,
    size: (u32, u32),
}

impl Surface {
    pub fn create(parent: isize) -> Option<Self> {
        static REGISTER: Once = Once::new();
        // SAFETY: a null name returns the handle of this executable.
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        REGISTER.call_once(|| {
            let class = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: instance,
                lpszClassName: CLASS.as_ptr(),
                // SAFETY: stock objects always exist and need no cleanup.
                hbrBackground: unsafe { GetStockObject(BLACK_BRUSH) },
                ..Default::default()
            };
            // SAFETY: `class` is complete and the name is NUL-terminated.
            unsafe { RegisterClassW(&class) };
        });
        // SAFETY: class and parent exist, failure is checked below.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_NOPARENTNOTIFY,
                CLASS.as_ptr(),
                ptr::null(),
                WS_CHILD | WS_CLIPCHILDREN,
                0,
                0,
                FIRST_SIZE.0,
                FIRST_SIZE.1,
                parent as HWND,
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        (!window.is_null()).then(|| Self {
            window: window as isize,
            parent,
            insets: Insets::default(),
            size: (FIRST_SIZE.0 as u32, FIRST_SIZE.1 as u32),
        })
    }

    pub fn handle(&self) -> isize {
        self.window
    }

    pub fn show(&self) {
        // SAFETY: `window` lives until drop.
        unsafe { ShowWindow(self.window as HWND, SW_SHOWNA) };
    }

    pub fn set_insets(&mut self, insets: Insets) {
        self.insets = insets;
    }

    /// Fits the surface into the main window and returns its size in physical
    /// pixels. A minimised window keeps the last size.
    pub fn arrange(&mut self, scale: f64) -> (u32, u32) {
        let mut client = RECT::default();
        // SAFETY: both windows exist, `client` is writable.
        let usable = unsafe {
            IsIconic(self.parent as HWND) == 0
                && GetClientRect(self.parent as HWND, &mut client) != 0
        };
        if !usable {
            return self.size;
        }
        let area = place(self.insets, (client.right, client.bottom), scale);
        // SAFETY: as above.
        unsafe {
            SetWindowPos(
                self.window as HWND,
                HWND_BOTTOM,
                area.left,
                area.top,
                area.width,
                area.height,
                SWP_NOACTIVATE,
            );
        }
        self.size = area.size();
        self.size
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: created by this object on the same thread.
        unsafe { DestroyWindow(self.window as HWND) };
    }
}

/// Identifies the monitor a window is on.
pub fn monitor(window: isize) -> isize {
    // SAFETY: invalid handles give the primary monitor or null.
    unsafe { MonitorFromWindow(window as HWND, MONITOR_DEFAULTTONEAREST) as isize }
}
