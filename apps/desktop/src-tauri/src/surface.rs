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

use serde::Deserialize;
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

/// Distance of the video area to the edges of the page in CSS pixels.
/// All zero means that it fills the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
pub struct Insets {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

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
                0,
                0,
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
            size: (0, 0),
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
                area.right - area.left,
                area.bottom - area.top,
                SWP_NOACTIVATE,
            );
        }
        self.size = (
            (area.right - area.left) as u32,
            (area.bottom - area.top) as u32,
        );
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

fn place(insets: Insets, (width, height): (i32, i32), scale: f64) -> RECT {
    let pixels = |inset: f64, limit: i32| {
        let inset = if inset.is_finite() {
            inset.max(0.0)
        } else {
            0.0
        };
        ((inset * scale).round() as i32).clamp(0, limit)
    };
    let (left, top) = (pixels(insets.left, width), pixels(insets.top, height));
    RECT {
        left,
        top,
        right: (width - pixels(insets.right, width)).max(left),
        bottom: (height - pixels(insets.bottom, height)).max(top),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(insets: [f64; 4], size: (i32, i32), scale: f64) -> [i32; 4] {
        let [left, top, right, bottom] = insets;
        let area = place(
            Insets {
                left,
                top,
                right,
                bottom,
            },
            size,
            scale,
        );
        [area.left, area.top, area.right, area.bottom]
    }

    #[test]
    fn fills_the_window_without_insets() {
        assert_eq!(placed([0.0; 4], (2560, 1440), 1.5), [0, 0, 2560, 1440]);
    }

    #[test]
    fn insets_follow_the_display_scale() {
        assert_eq!(
            placed([10.0, 20.0, 30.0, 40.0], (1000, 1000), 1.5),
            [15, 30, 955, 940]
        );
    }

    #[test]
    fn nonsense_never_gives_a_negative_size() {
        assert_eq!(
            placed([f64::NAN, -5.0, 9e9, 9e9], (100, 100), 1.0),
            [0, 0, 0, 0]
        );
        assert_eq!(
            placed([80.0, 80.0, 80.0, 80.0], (100, 100), 1.0),
            [80, 80, 80, 80]
        );
    }
}
