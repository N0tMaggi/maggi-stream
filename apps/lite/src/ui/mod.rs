//! A small interface toolkit: pages are drawn anew from the state on every
//! paint and leave behind a list of the places that react to the pointer.

mod frame;
#[cfg(target_os = "linux")]
mod linux;
mod scroll;
pub mod theme;
mod widgets;
pub mod window;
#[cfg(windows)]
mod windows;

pub use frame::{Drag, Frame, Hit, Output, Target};
pub use scroll::{ScrollId, Scrolls};
pub use widgets::{ButtonKind, CONTROL_HEIGHT, LABEL};
pub use window::{Cursor, Field, FieldEvent, Input, Key, KeyCode, Place, Timer, Zone};

#[cfg(target_os = "linux")]
use self::linux as platform;
#[cfg(windows)]
use self::windows as platform;
pub use platform::{
    Fields, Layer, Painter, Surface, Window, run, set_cursor, speaks_german, trim_memory, wake,
};
