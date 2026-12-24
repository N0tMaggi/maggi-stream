use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use gdkx11::X11Window;
use gtk::prelude::*;
use tauri::{AppHandle, Manager, WebviewWindow, WebviewWindowBuilder, Window, Wry};

use crate::error::Result;
use crate::surface;

/// WebKit leaves custom schemes as they are.
pub const MEDIA_ORIGIN: &str = "media://localhost";
/// Scheme and host of the bundled page.
pub const PAGE_ORIGIN: (&str, &str) = ("tauri", "localhost");

/// Call before anything else, while there is only one thread.
pub fn prepare_process() -> std::result::Result<(), Box<dyn Error>> {
    if env::var_os("DISPLAY").is_none_or(|display| display.is_empty()) {
        return Err("an X server is needed, on Wayland desktops that is XWayland".into());
    }
    // SAFETY: no other thread can read the environment yet.
    unsafe {
        // The window of mpv can only be placed inside an X11 window.
        env::set_var("GDK_BACKEND", "x11");
        let setting = "WEBKIT_DISABLE_DMABUF_RENDERER";
        if env::var_os(setting).is_none() && nvidia_draws_the_desktop() {
            env::set_var(setting, "1");
        }
    }
    Ok(())
}

/// With the driver of NVIDIA, WebKit often shows an empty page if it passes its
/// pictures on in graphics memory.
fn nvidia_draws_the_desktop() -> bool {
    let cards = fs::read_dir("/sys/class/drm").into_iter().flatten();
    cards.flatten().any(|card| {
        let device = card.path().join("device");
        let driver = fs::read_link(device.join("driver")).unwrap_or_default();
        let is_first = fs::read_to_string(device.join("boot_vga"));
        driver.file_name() == Some("nvidia".as_ref())
            && is_first.is_ok_and(|first| first.trim() == "1")
    }) || is_only_card_nvidia()
}

/// Without kernel mode setting the card is not listed there.
fn is_only_card_nvidia() -> bool {
    Path::new("/proc/driver/nvidia/version").exists() && !Path::new("/sys/class/drm/card0").exists()
}

pub fn window_options<'a, M: Manager<Wry>>(
    builder: WebviewWindowBuilder<'a, Wry, M>,
) -> WebviewWindowBuilder<'a, Wry, M> {
    // Only a window of this kind can hold a page with transparent parts.
    builder.transparent(true)
}

pub fn prepare_window(window: &WebviewWindow) -> tauri::Result<()> {
    surface::prepare(window)
}

/// Call on the main thread.
pub fn window_id(window: &Window) -> Option<isize> {
    let window = window.gtk_window().ok()?.window()?;
    let id = window.downcast::<X11Window>().ok()?.xid();
    isize::try_from(id).ok()
}

/// The mpv of the system.
pub fn mpv(_app: &AppHandle) -> Result<PathBuf> {
    Ok(maggi_mpv::find_mpv()?)
}
