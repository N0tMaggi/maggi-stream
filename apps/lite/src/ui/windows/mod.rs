//! A normal window of Windows, with child windows for text fields and controls.

mod field;
mod layer;
mod window;

use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::System::Memory::{GetProcessHeap, HEAP_FLAGS, HeapCompact};

pub use self::field::Fields;
pub use self::layer::{Layer, Surface};
pub use self::window::{Painter, Window, run, set_cursor, wake};

pub fn speaks_german() -> bool {
    const PRIMARY_LANGUAGE: u16 = 0x3ff;
    const GERMAN: u16 = 0x07;
    // SAFETY: takes no arguments and cannot fail.
    unsafe { GetUserDefaultUILanguage() & PRIMARY_LANGUAGE == GERMAN }
}

/// Gives memory that is free back to the system.
pub fn trim_memory() {
    // SAFETY: the heap of the process always exists.
    unsafe {
        if let Ok(heap) = GetProcessHeap() {
            HeapCompact(heap, HEAP_FLAGS(0));
        }
    }
}
