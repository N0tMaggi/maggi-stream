//! Child windows of the main window.
//!
//! mpv draws into a [`Surface`]. The controls lie above it as [`Layer`]s with
//! per-pixel transparency, each only as large as what it shows. All of them are
//! disabled, which makes Windows deliver every pointer message to the main window.

use std::ffi::c_void;
use std::sync::Once;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLACK_BRUSH, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetStockObject,
    HBRUSH, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_BOTTOM, HWND_TOP, RegisterClassW,
    SW_SHOWNA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow,
    ULW_ALPHA, UpdateLayeredWindow, WINDOW_EX_STYLE, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN,
    WS_CLIPSIBLINGS, WS_DISABLED, WS_EX_LAYERED, WS_EX_NOPARENTNOTIFY,
};
use windows::core::{PCWSTR, Result, w};

use super::window::Window;
use crate::gfx::Buffer;
use crate::ui::Place;

const CLASS: PCWSTR = w!("MaggiStreamChild");

fn create(parent: HWND, style: WINDOW_EX_STYLE, size: (i32, i32)) -> Result<HWND> {
    static REGISTER: Once = Once::new();
    // SAFETY: the class is complete, registered once and exists afterwards.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        REGISTER.call_once(|| {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: CLASS,
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                ..Default::default()
            });
        });
        CreateWindowExW(
            style | WS_EX_NOPARENTNOTIFY,
            CLASS,
            None,
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | WS_DISABLED,
            0,
            0,
            size.0,
            size.1,
            Some(parent),
            None,
            Some(instance),
            None,
        )
    }
}

/// The size of a [`Surface`] until the main window has one. mpv ends with an error when it has to draw into
/// nothing, which happens when a film starts while the window is minimised.
const FIRST_SIZE: (i32, i32) = (1280, 720);

/// Where mpv puts its own window. Lives on the thread of the main window and is
/// destroyed after mpv has ended.
pub struct Surface(HWND);

impl Surface {
    pub fn create(parent: Window) -> Result<Self> {
        create(parent.handle(), WINDOW_EX_STYLE(0), FIRST_SIZE).map(Self)
    }

    pub fn handle(&self) -> isize {
        self.0.0 as isize
    }

    pub fn arrange(&self, width: i32, height: i32) {
        // SAFETY: the window belongs to this object.
        unsafe {
            let _ = SetWindowPos(
                self.0,
                Some(HWND_BOTTOM),
                0,
                0,
                width,
                height,
                SWP_NOACTIVATE,
            );
            let _ = ShowWindow(self.0, SW_SHOWNA);
        }
    }

    pub fn hide(&self) {
        // SAFETY: the window belongs to this object.
        unsafe {
            let _ = ShowWindow(self.0, windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: created by this object on the same thread.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

pub struct Layer {
    window: HWND,
    place: Place,
}

impl Layer {
    pub fn create(parent: Window) -> Result<Self> {
        Ok(Self {
            window: create(parent.handle(), WS_EX_LAYERED, (0, 0))?,
            place: Place::default(),
        })
    }

    pub fn raise(&self) {
        // SAFETY: the window belongs to this object.
        let _ = unsafe {
            SetWindowPos(
                self.window,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
    }

    /// Returns true when the size has changed and the content is outdated.
    pub fn arrange(&mut self, place: Place) -> bool {
        if place == self.place {
            return false;
        }
        let resized = (place.width, place.height) != (self.place.width, self.place.height);
        self.place = place;
        // SAFETY: the window belongs to this object.
        let _ = unsafe {
            SetWindowPos(
                self.window,
                None,
                place.x,
                place.y,
                place.width,
                place.height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
        };
        resized
    }

    /// Windows keeps a copy, the buffer can go afterwards.
    pub fn show(&self, buffer: &Buffer) -> Result<()> {
        let (width, height) = (self.place.width, self.place.height);
        let info = bitmap_info(width, height);
        // SAFETY: the section has room for all rows of the buffer. Everything
        // created here is released again.
        unsafe {
            let context = CreateCompatibleDC(None);
            let mut rows: *mut c_void = std::ptr::null_mut();
            let section = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut rows, None, 0);
            let result = section.and_then(|section| {
                let copied = buffer.read(|data| {
                    let size = data.len().min(width as usize * height as usize * 4);
                    std::ptr::copy_nonoverlapping(data.as_ptr(), rows.cast(), size);
                });
                let previous = SelectObject(context, section.into());
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                    ..Default::default()
                };
                let shown = UpdateLayeredWindow(
                    self.window,
                    None,
                    None,
                    Some(&SIZE {
                        cx: width,
                        cy: height,
                    }),
                    Some(context),
                    Some(&POINT::default()),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                );
                SelectObject(context, previous);
                let _ = DeleteObject(section.into());
                copied.and(shown)
            });
            let _ = DeleteDC(context);
            result?;
            let _ = ShowWindow(self.window, SW_SHOWNA);
        }
        Ok(())
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        // SAFETY: created by this object on the same thread.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// Rows from top to bottom with 32 bits per pixel.
pub fn bitmap_info(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Both kinds of windows leave everything to Windows.
extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: passes on what Windows has handed over.
    unsafe { DefWindowProcW(window, message, w, l) }
}
