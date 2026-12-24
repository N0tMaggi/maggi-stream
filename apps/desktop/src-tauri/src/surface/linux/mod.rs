//! The video below the page on X11.
//!
//! X11 does not blend windows inside a window, and two separate windows never move
//! quite together. Therefore video and page are windows inside the main window that
//! the X server draws into memory only, and [`Blender`] puts them together in a third
//! one on top. That one lets all input through. For the desktop it is a single
//! window, so this works with every window manager and without a compositor.
//!
//! Without an open player nothing of this exists, and the page is drawn as usual.

mod blender;

use std::cell::{Cell, RefCell};

use gdkx11::X11Window;
use gtk::cairo::Operator;
use gtk::glib::Propagation;
use gtk::prelude::*;
use tauri::WebviewWindow;

use self::blender::Blender;
use super::{Area, Insets, place};

/// `--color-bg` of the page.
const BACKGROUND: f64 = 13.0 / 255.0;

thread_local! {
    /// The webview. GTK belongs to the main thread.
    static PAGE: RefCell<Option<gtk::Widget>> = const { RefCell::new(None) };
    static VIDEO_SHOWN: Cell<bool> = const { Cell::new(false) };
}

/// Gives the page a window of its own inside the main window.
pub fn prepare(window: &WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|webview| {
        let page: gtk::Widget = webview.inner().upcast();
        page.realize();
        if let Some(window) = page.window() {
            window.ensure_native();
        }
        page.connect_enter_notify_event(|page, _| {
            correct_position(page);
            Propagation::Proceed
        });
        // Runs before the page draws itself, which is transparent in the player.
        page.connect_draw(|_, canvas| {
            let opaque = !VIDEO_SHOWN.get();
            let alpha = if opaque { 1.0 } else { 0.0 };
            canvas.set_operator(Operator::Source);
            canvas.set_source_rgba(BACKGROUND, BACKGROUND, BACKGROUND, alpha);
            // Fails only for a canvas that is broken anyway.
            let _ = canvas.paint();
            canvas.set_operator(Operator::Over);
            Propagation::Proceed
        });
        PAGE.set(Some(page));
    })
}

/// Some window managers place the window without GDK noticing it. Tauri would then
/// look for the edges that resize the window in the wrong place, and take clicks away
/// from the page there. Moving the window to where it is makes them report the place.
fn correct_position(page: &gtk::Widget) {
    let Some(window) = page.toplevel().and_then(|toplevel| toplevel.window()) else {
        return;
    };
    let (_, x, y) = window.origin();
    if window.position() != (x, y) {
        window.move_(x, y);
    }
}

/// Must be created, moved and dropped on the main thread.
pub struct Surface {
    blender: Blender,
    insets: Insets,
    size: (u32, u32),
}

impl Surface {
    pub fn create(parent: isize) -> Option<Self> {
        let page = PAGE.with_borrow(|page| {
            let window = page.as_ref()?.window()?;
            Some(window.downcast::<X11Window>().ok()?.xid())
        })?;
        Some(Self {
            blender: Blender::start(parent as u32, page as u32).ok()?,
            insets: Insets::default(),
            size: (0, 0),
        })
    }

    pub fn handle(&self) -> isize {
        self.blender.video() as isize
    }

    pub fn show(&self) {
        show_video(true);
        self.blender.show();
    }

    pub fn set_insets(&mut self, insets: Insets) {
        let zoom = page_zoom(insets.page_width);
        self.insets = Insets {
            left: insets.left * zoom,
            top: insets.top * zoom,
            right: insets.right * zoom,
            bottom: insets.bottom * zoom,
            ..insets
        };
    }

    /// Fits the surface into the main window and returns its size in physical pixels.
    /// The blender itself follows the window, so this only tells it new insets.
    pub fn arrange(&mut self, scale: f64) -> (u32, u32) {
        if let Some(size) = self.blender.arrange(self.insets, scale) {
            self.size = size;
        }
        self.size
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        show_video(false);
    }
}

/// WebKit enlarges the page when the desktop asks for larger text. That is not part of
/// the scale of the window.
fn page_zoom(page_width: f64) -> f64 {
    let window_width = PAGE.with_borrow(|page| page.as_ref().map(|page| page.allocated_width()));
    match window_width {
        Some(width) if width > 0 && page_width > 0.0 => f64::from(width) / page_width,
        _ => 1.0,
    }
}

fn show_video(shown: bool) {
    VIDEO_SHOWN.set(shown);
    PAGE.with_borrow(|page| {
        if let Some(page) = page {
            page.queue_draw();
        }
    });
}

/// Only needed to notice a change of HDR, which X11 does not have.
pub fn monitor(_window: isize) -> isize {
    0
}
