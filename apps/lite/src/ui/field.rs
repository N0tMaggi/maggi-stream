//! Text fields are the ones of Windows. They bring selection, clipboard, input
//! methods and password handling along.

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, DeleteObject, FW_NORMAL,
    HFONT, OUT_DEFAULT_PRECIS,
};
use windows::Win32::UI::Controls::{EM_SETCUEBANNER, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE, VK_RETURN, VK_TAB};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, ES_AUTOHSCROLL, ES_PASSWORD, GetWindowTextLengthW, GetWindowTextW, HMENU,
    SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPos, SetWindowTextW,
    ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CHAR, WM_KEYDOWN, WM_SETFONT, WS_CHILD,
};
use windows::core::{HSTRING, Result, w};

use super::window::{self, Input};
use crate::gfx::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Address,
    Username,
    Password,
    Search,
}

const ALL: [Field; 4] = [
    Field::Address,
    Field::Username,
    Field::Password,
    Field::Search,
];

impl Field {
    /// The control id inside the main window.
    const fn id(self) -> usize {
        self as usize + 1
    }

    pub fn from_id(id: usize) -> Option<Self> {
        ALL.into_iter().find(|field| field.id() == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldEvent {
    Changed,
    Submitted,
    Left { backwards: bool },
    Cancelled,
}

struct Edit {
    field: Field,
    window: HWND,
    place: Option<Rect>,
    /// Shown while the field is empty.
    hint: &'static str,
}

pub struct Fields {
    parent: HWND,
    edits: Vec<Edit>,
    font: HFONT,
    scale: f32,
}

impl Fields {
    pub fn new(parent: HWND, scale: f32) -> Self {
        Self {
            parent,
            edits: Vec::new(),
            font: font(scale),
            scale,
        }
    }

    pub fn set_scale(&mut self, scale: f32) {
        let old = std::mem::replace(&mut self.font, font(scale));
        self.scale = scale;
        for edit in &mut self.edits {
            edit.place = None;
            set_font(edit.window, self.font);
        }
        // SAFETY: no field uses the old font any more.
        unsafe {
            let _ = DeleteObject(old.into());
        }
    }

    /// Shows exactly the given fields. The others keep their text.
    pub fn arrange(&mut self, wanted: &[(Field, Rect, &'static str)]) {
        for (field, ..) in wanted {
            if self.window(*field).is_none()
                && let Ok(window) = create(self.parent, *field, self.font)
            {
                self.edits.push(Edit {
                    field: *field,
                    window,
                    place: None,
                    hint: "",
                });
            }
        }
        for edit in &mut self.edits {
            let wanted = wanted.iter().find(|(field, ..)| *field == edit.field);
            if let Some((_, _, hint)) = wanted.filter(|(_, _, hint)| *hint != edit.hint) {
                edit.hint = hint;
                let text = HSTRING::from(*hint);
                // SAFETY: the field copies the text during the call.
                unsafe {
                    SendMessageW(
                        edit.window,
                        EM_SETCUEBANNER,
                        Some(WPARAM(1)),
                        Some(LPARAM(text.as_ptr() as isize)),
                    );
                }
            }
            let place = wanted.map(|(_, rect, _)| *rect);
            if place == edit.place {
                continue;
            }
            edit.place = place;
            // SAFETY: the window belongs to this object.
            unsafe {
                if let Some(rect) = place {
                    let pixels = |value: f32| (value * self.scale).round() as i32;
                    let _ = SetWindowPos(
                        edit.window,
                        None,
                        pixels(rect.x),
                        pixels(rect.y),
                        pixels(rect.w),
                        pixels(rect.h),
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                let _ = ShowWindow(
                    edit.window,
                    if place.is_some() { SW_SHOWNA } else { SW_HIDE },
                );
            }
        }
    }

    pub fn text(&self, field: Field) -> String {
        let Some(window) = self.window(field) else {
            return String::new();
        };
        // SAFETY: the buffer has room for the text and its NUL.
        unsafe {
            let mut buffer = vec![0; GetWindowTextLengthW(window) as usize + 1];
            let length = GetWindowTextW(window, &mut buffer) as usize;
            let text = String::from_utf16_lossy(&buffer[..length]);
            if field == Field::Password {
                buffer.fill(0);
            }
            text
        }
    }

    pub fn set_text(&self, field: Field, text: &str) {
        if let Some(window) = self.window(field) {
            // SAFETY: the window belongs to this object.
            let _ = unsafe { SetWindowTextW(window, &HSTRING::from(text)) };
        }
    }

    /// Moves the keyboard into the field and selects its text.
    pub fn focus(&self, field: Field) {
        if let Some(window) = self.window(field) {
            // SAFETY: the window belongs to this object.
            unsafe {
                let _ = SetFocus(Some(window));
                SendMessageW(window, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            }
        }
    }

    fn window(&self, field: Field) -> Option<HWND> {
        self.edits
            .iter()
            .find(|edit| edit.field == field)
            .map(|edit| edit.window)
    }
}

impl Drop for Fields {
    fn drop(&mut self) {
        // SAFETY: created by this object. The windows go with their parent.
        unsafe {
            let _ = DeleteObject(self.font.into());
        }
    }
}

fn create(parent: HWND, field: Field, font: HFONT) -> Result<HWND> {
    let password = if field == Field::Password {
        ES_PASSWORD
    } else {
        0
    };
    // SAFETY: the class is part of Windows and the parent exists.
    unsafe {
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            None,
            WS_CHILD | WINDOW_STYLE((ES_AUTOHSCROLL | password) as u32),
            0,
            0,
            0,
            0,
            Some(parent),
            // For child windows this is their number.
            Some(HMENU(field.id() as *mut _)),
            None::<HINSTANCE>,
            None,
        )?;
        let _ = SetWindowSubclass(window, Some(procedure), field.id(), 0);
        set_font(window, font);
        Ok(window)
    }
}

fn font(scale: f32) -> HFONT {
    // SAFETY: plain call, the owner frees the font.
    unsafe {
        CreateFontW(
            -(14.0 * scale).round() as i32,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        )
    }
}

fn set_font(window: HWND, font: HFONT) {
    // SAFETY: both belong to the caller.
    unsafe {
        SendMessageW(
            window,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        )
    };
}

/// Hands the keys that leave a field to the app.
extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    let key = wparam.0 as u16;
    let leaves = [VK_RETURN, VK_TAB, VK_ESCAPE].iter().any(|k| k.0 == key);
    if message == WM_CHAR && leaves {
        // Windows would beep.
        return LRESULT(0);
    }
    if message == WM_KEYDOWN
        && leaves
        && let Some(field) = Field::from_id(id)
    {
        let event = if key == VK_RETURN.0 {
            FieldEvent::Submitted
        } else if key == VK_ESCAPE.0 {
            FieldEvent::Cancelled
        } else {
            FieldEvent::Left {
                backwards: window::shift_down(),
            }
        };
        window::send(Input::Field(field, event));
        return LRESULT(0);
    }
    // SAFETY: called with the arguments of this procedure.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}
