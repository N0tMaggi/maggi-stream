//! A window of X11. On Wayland it runs through XWayland, which every desktop
//! has and which mpv needs as well to play inside of it.

mod clipboard;
mod display;
mod field;
mod keyboard;
mod layer;
mod window;

pub use self::field::Fields;
pub use self::layer::{Layer, Surface};
pub use self::window::{Painter, Window, run, set_cursor, wake};

pub fn speaks_german() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .is_some_and(|locale| locale.starts_with("de"))
}

/// Gives memory that is free back to the system.
pub fn trim_memory() {
    // SAFETY: plain call.
    unsafe { libc::malloc_trim(0) };
}

/// Paint buffers come and go: freed memory should not stay with the process.
fn limit_memory() {
    // SAFETY: plain calls before there is a second thread.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
        libc::mallopt(libc::M_MMAP_THRESHOLD, 128 << 10);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 256 << 10);
    }
}
