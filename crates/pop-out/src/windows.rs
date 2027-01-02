//! The window itself. It has no frame of its own: the film fills it, and edges, dragging
//! and shadow are still the ones of Windows. The controls are a second window above the
//! film that lets every pointer message through.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::ptr;
use std::rc::Rc;
use std::sync::Once;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER,
    BLACK_BRUSH, BLENDFUNCTION, CLIP_DEFAULT_PRECIS, ClientToScreen, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    FW_SEMIBOLD, GdiFlush, GetMonitorInfoW, GetStockObject, GetTextExtentPoint32W, HDC,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, MonitorFromWindow, OUT_DEFAULT_PRECIS,
    ScreenToClient, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemServices::MK_LBUTTON;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetCapture, GetKeyboardLayout, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, VK_DOWN, VK_ESCAPE, VK_LEFT,
    VK_RIGHT, VK_SPACE, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DestroyWindow, GA_PARENT,
    GWL_EXSTYLE, GWLP_USERDATA, GetAncestor, GetClientRect, GetCursorPos, GetWindowLongPtrW,
    GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT,
    HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_BOTTOM, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IsWindow,
    KillTimer, LWA_ALPHA, LoadCursorW, MINMAXINFO, PostMessageW, RegisterClassW, SW_HIDE,
    SW_SHOWNA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, SetCursor,
    SetLayeredWindowAttributes, SetParent, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    ULW_ALPHA, UpdateLayeredWindow, WM_APP, WM_CAPTURECHANGED, WM_CLOSE, WM_DPICHANGED,
    WM_GETMINMAXINFO, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCALCSIZE, WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST,
    WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCMOUSEMOVE, WM_SETCURSOR, WM_TIMER,
    WM_WINDOWPOSCHANGED, WNDCLASSW, WS_CLIPCHILDREN, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_THICKFRAME,
};

use crate::layout::{self, Memory, Part, Place};
use crate::paint::{self, Canvas};
use crate::{Event, Screen};

/// The view has changed.
const WM_VIEW: u32 = WM_APP + 1;
/// Events are waiting. They are handed over from the message loop and never while the app
/// is in the middle of a call to this window.
const WM_EVENTS: u32 = WM_APP + 2;

const TIMER: usize = 1;
const TIMER_MS: u32 = 200;
const HIDE_AFTER: Duration = Duration::from_millis(2500);
const BORDER: f32 = 6.0;

/// Together with Ctrl and Alt. Works in every program while the window is open, because
/// nobody can click into a locked one.
const LOCK_KEY: u16 = b'O' as u16;
const HOTKEY: i32 = 1;

/// Belongs to the thread that has opened it, and must be dropped there.
pub struct PopOut {
    window: isize,
    video: isize,
    /// Where the video has come from.
    home: isize,
    was_disabled: bool,
    screen: Screen,
}

struct State {
    overlay: Cell<HWND>,
    video: HWND,
    screen: Screen,
    memory: PathBuf,
    aspect: Cell<f64>,
    events: RefCell<VecDeque<Event>>,
    on_event: Box<dyn Fn(Event)>,
    shown: Cell<bool>,
    moved_at: Cell<Instant>,
    pointer: Cell<(i32, i32)>,
    hover: Cell<Option<Part>>,
    /// The lock has just changed, which shows for a moment wherever the pointer is.
    announces: Cell<bool>,
    pressed: Cell<Option<Part>>,
    /// Position while the seek bar is dragged.
    scrub: Cell<Option<f64>>,
    drag: Cell<Option<Drag>>,
    /// The mouse goes through the window to whatever is below.
    locked: Cell<bool>,
    has_key: Cell<bool>,
}

/// The window is being moved, or one of its edges.
#[derive(Clone, Copy)]
struct Drag {
    edge: (i32, i32),
    /// Where both were when it began.
    pointer: (i32, i32),
    place: Place,
}

impl PopOut {
    /// Moves `video`, a child window of this thread, into a new window. `memory` is the
    /// file that keeps the place of the window. Dropping moves the video back.
    pub fn open(
        video: isize,
        screen: &Screen,
        title: &str,
        memory: PathBuf,
        on_event: impl Fn(Event) + 'static,
    ) -> Option<Self> {
        let video_window = video as HWND;
        // SAFETY: an invalid window gives null.
        let home = unsafe { GetAncestor(video_window, GA_PARENT) };
        if home.is_null() {
            return None;
        }
        let aspect = layout::sane_aspect(screen.view().aspect);
        let stored = stored(&memory);
        let place = first_place(home, stored.map(|stored| stored.place), aspect);
        let state = Rc::new(State {
            overlay: Cell::new(ptr::null_mut()),
            video: video_window,
            screen: screen.clone(),
            memory,
            aspect: Cell::new(aspect),
            events: RefCell::default(),
            on_event: Box::new(on_event),
            shown: Cell::new(false),
            moved_at: Cell::new(Instant::now()),
            pointer: Cell::new((i32::MIN, 0)),
            hover: Cell::new(None),
            announces: Cell::new(false),
            pressed: Cell::new(None),
            scrub: Cell::new(None),
            drag: Cell::new(None),
            locked: Cell::new(false),
            has_key: Cell::new(false),
        });
        let title = wide(title);
        let class = register();
        // SAFETY: the class exists and the texts end with a zero. The window keeps its own
        // reference to `state` from WM_NCCREATE to WM_NCDESTROY.
        unsafe {
            let instance = GetModuleHandleW(ptr::null());
            let window = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class,
                title.as_ptr(),
                WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN,
                place.x,
                place.y,
                place.width,
                place.height,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                Rc::as_ptr(&state).cast(),
            );
            if window.is_null() {
                return None;
            }
            // The owner takes it along when it goes.
            state.overlay.set(CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE,
                class,
                ptr::null(),
                WS_POPUP,
                place.x,
                place.y,
                place.width,
                place.height,
                window,
                ptr::null_mut(),
                instance,
                ptr::null(),
            ));
            // Not known before Windows 11.
            let corners = DWMWCP_ROUND;
            DwmSetWindowAttribute(
                window,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&raw const corners).cast(),
                size_of_val(&corners) as u32,
            );
            if SetParent(video_window, window).is_null() {
                DestroyWindow(window);
                return None;
            }
            // Windows passes over disabled windows when it looks for the one below the pointer.
            let was_disabled = EnableWindow(video_window, 0) != 0;
            screen.attach(Some(window as isize));
            SetWindowPos(
                window,
                HWND_TOPMOST,
                place.x,
                place.y,
                place.width,
                place.height,
                SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            state.arrange(window);
            ShowWindow(window, SW_SHOWNA);
            let keys = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
            let has_key = RegisterHotKey(window, HOTKEY, keys, u32::from(LOCK_KEY)) != 0;
            state.has_key.set(has_key);
            // Without the key nobody would know how to get out of it.
            if has_key && stored.is_some_and(|stored| stored.locked) {
                state.set_locked(window, true);
            }
            Some(Self {
                window: window as isize,
                video,
                home: home as isize,
                was_disabled,
                screen: screen.clone(),
            })
        }
    }

    pub fn id(&self) -> isize {
        self.window
    }

    /// Size of the film in physical pixels.
    pub fn size(&self) -> (u32, u32) {
        let (width, height) = client_size(self.window as HWND);
        (width as u32, height as u32)
    }
}

impl Drop for PopOut {
    fn drop(&mut self) {
        self.screen.attach(None);
        let video = self.video as HWND;
        // SAFETY: plain calls on the thread of the windows. The video may be gone already.
        unsafe {
            UnregisterHotKey(self.window as HWND, HOTKEY);
            ShowWindow(self.window as HWND, SW_HIDE);
            if IsWindow(video) != 0 {
                SetParent(video, self.home as HWND);
                EnableWindow(video, i32::from(!self.was_disabled));
            }
            DestroyWindow(self.window as HWND);
        }
    }
}

pub fn view_changed(window: isize) {
    // SAFETY: posting to a window that is gone fails without harm.
    unsafe { PostMessageW(window as HWND, WM_VIEW, 0, 0) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn register() -> *const u16 {
    const CLASS: *const u16 = windows_sys::w!("MaggiPopOut");
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        // SAFETY: the class is complete, its name ends with a zero.
        unsafe {
            RegisterClassW(&WNDCLASSW {
                style: CS_DBLCLKS,
                lpfnWndProc: Some(procedure),
                hInstance: GetModuleHandleW(ptr::null()),
                lpszClassName: CLASS,
                hbrBackground: GetStockObject(BLACK_BRUSH),
                ..Default::default()
            });
        }
    });
    CLASS
}

fn scale_of(window: HWND) -> f32 {
    // SAFETY: a window that is gone gives 0.
    unsafe { GetDpiForWindow(window) }.max(96) as f32 / 96.0
}

fn client_size(window: HWND) -> (i32, i32) {
    let mut client = RECT::default();
    // SAFETY: `client` is writable.
    unsafe { GetClientRect(window, &mut client) };
    // mpv must never have to draw into nothing.
    (client.right.max(1), client.bottom.max(1))
}

fn to_place(rect: &RECT) -> Place {
    Place {
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    }
}

fn place_of(window: HWND) -> Place {
    let mut rect = RECT::default();
    // SAFETY: `rect` is writable.
    unsafe { GetWindowRect(window, &mut rect) };
    to_place(&rect)
}

/// The monitor without the taskbar.
fn free_area(monitor: windows_sys::Win32::Graphics::Gdi::HMONITOR) -> Place {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` carries its size.
    unsafe { GetMonitorInfoW(monitor, &mut info) };
    to_place(&info.rcWork)
}

fn nearest_area(place: Place) -> Place {
    let rect = RECT {
        left: place.x,
        top: place.y,
        right: place.x.saturating_add(place.width),
        bottom: place.y.saturating_add(place.height),
    };
    // SAFETY: `rect` is readable.
    free_area(unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST) })
}

fn stored(memory: &PathBuf) -> Option<Memory> {
    let bytes = std::fs::read(memory).ok()?;
    let memory: Memory = serde_json::from_slice(&bytes).ok()?;
    let place = memory.place;
    // Whatever is in the file, the calculations with it must not overflow.
    let usable = (100..20_000).contains(&place.width)
        && (50..20_000).contains(&place.height)
        && place.x.abs() < 100_000
        && place.y.abs() < 100_000;
    usable.then_some(memory)
}

/// Where the window was the last time, or a corner of the monitor of the app.
fn first_place(home: HWND, stored: Option<Place>, aspect: f64) -> Place {
    if let Some(place) = stored {
        return place.shaped(aspect).inside(nearest_area(place));
    }
    // SAFETY: plain call, gives a monitor in any case.
    let area = free_area(unsafe { MonitorFromWindow(home, MONITOR_DEFAULTTONEAREST) });
    Place::first(area, scale_of(home))
        .shaped(aspect)
        .inside(area)
}

fn move_to(window: HWND, place: Place) {
    // SAFETY: plain call.
    unsafe {
        SetWindowPos(
            window,
            ptr::null_mut(),
            place.x,
            place.y,
            place.width,
            place.height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

impl State {
    fn send(&self, window: HWND, event: Event) {
        let mut events = self.events.borrow_mut();
        // A window that is being dragged only has to say so once.
        if event != Event::Moved || !events.contains(&event) {
            events.push_back(event);
        }
        // SAFETY: plain call.
        unsafe { PostMessageW(window, WM_EVENTS, 0, 0) };
    }

    /// Fits the film into the window and puts the controls above it.
    fn arrange(&self, window: HWND) {
        let (width, height) = client_size(window);
        // SAFETY: plain call, the video is a child of this window.
        unsafe {
            SetWindowPos(self.video, HWND_BOTTOM, 0, 0, width, height, SWP_NOACTIVATE);
            ShowWindow(self.video, SW_SHOWNA);
        }
        if self.shown.get() {
            self.paint(window);
        }
    }

    fn parts(&self, window: HWND) -> Vec<(Part, layout::Rect)> {
        let (width, height) = client_size(window);
        let next = self.screen.view().next;
        layout::parts(width as f32, height as f32, scale_of(window), next)
    }

    /// The part at a point of the screen.
    fn part_at(&self, window: HWND, x: i32, y: i32) -> Option<Part> {
        layout::part_at(&self.parts(window), to_client(window, x, y))
    }

    fn pointer_moved(&self, window: HWND, at: (i32, i32)) {
        if self.locked.get() {
            return;
        }
        // Windows repeats the last position whenever a window below it changes.
        if self.pointer.replace(at) == at && self.shown.get() {
            return;
        }
        self.moved_at.set(Instant::now());
        let hover = self.part_at(window, at.0, at.1);
        let changed = self.hover.replace(hover) != hover;
        if self.scrub.get().is_some() {
            self.scrub.set(self.seek_target(window, at.0));
            self.paint(window);
        } else if !self.shown.replace(true) {
            self.paint(window);
            // SAFETY: plain call, the timer goes with the window.
            unsafe { SetTimer(window, TIMER, TIMER_MS, None) };
        } else if changed {
            self.paint(window);
        }
    }

    /// Lets the mouse through to whatever is below, or takes it again.
    fn set_locked(&self, window: HWND, locked: bool) {
        // SAFETY: plain calls on the thread of the window.
        unsafe {
            if GetCapture() == window {
                ReleaseCapture();
            }
            // Only both together let the mouse through to other programs.
            let through = (WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
            if locked {
                SetWindowLongPtrW(window, GWL_EXSTYLE, style | through);
                // Without this a layered window stays invisible.
                SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA);
            } else {
                SetWindowLongPtrW(window, GWL_EXSTYLE, style & !through);
            }
        }
        self.locked.set(locked);
        self.hover.set(None);
        self.remember(window);
        // Shows how to get out of it, or that the controls are there again.
        self.announces.set(true);
        self.moved_at.set(Instant::now());
        self.shown.set(true);
        self.paint(window);
        // SAFETY: plain call, the timer goes with the window.
        unsafe { SetTimer(window, TIMER, TIMER_MS, None) };
    }

    /// Windows could move the window by itself, but then it stands still at times while the
    /// pointer goes on.
    fn drag_from(&self, window: HWND, edge: (i32, i32)) {
        self.drag.set(Some(Drag {
            edge,
            pointer: pointer(),
            place: place_of(window),
        }));
        // SAFETY: plain call.
        unsafe { SetCapture(window) };
    }

    fn drag_on(&self, window: HWND, drag: Drag) {
        let at = pointer();
        let by = (at.0 - drag.pointer.0, at.1 - drag.pointer.1);
        let place = if drag.edge == (0, 0) {
            Place {
                x: drag.place.x + by.0,
                y: drag.place.y + by.1,
                ..drag.place
            }
        } else {
            let aspect = self.aspect.get();
            let (smallest, _) = layout::smallest(aspect, scale_of(window));
            drag.place.dragged(drag.edge, by, aspect, smallest)
        };
        self.moved_at.set(Instant::now());
        if place != place_of(window) {
            move_to(window, place);
        }
    }

    /// Hides the controls once the pointer has left or rests.
    fn tick(&self, window: HWND) {
        let (x, y) = pointer();
        let place = place_of(window);
        let inside = !self.locked.get()
            && (place.x..place.x + place.width).contains(&x)
            && (place.y..place.y + place.height).contains(&y);
        let rested = self.moved_at.get().elapsed();
        let over = if inside {
            self.screen.view().playing && rested > HIDE_AFTER
        } else {
            // After a change of the lock the pointer is somewhere else.
            !self.announces.get() || rested > HIDE_AFTER
        };
        if self.pressed.get().is_none() && self.drag.get().is_none() && over {
            self.announces.set(false);
            self.shown.set(false);
            self.hover.set(None);
            // SAFETY: plain calls.
            unsafe {
                KillTimer(window, TIMER);
                ShowWindow(self.overlay.get(), SW_HIDE);
            }
        }
    }

    /// Position in the film that belongs to a place on the screen.
    fn seek_target(&self, window: HWND, x: i32) -> Option<f64> {
        let duration = self.screen.view().duration;
        let parts = self.parts(window);
        let (_, bar) = parts.iter().find(|(part, _)| *part == Part::Seek)?;
        let share = (to_client(window, x, 0).0 - bar.x) / bar.w;
        (duration > 0.0).then(|| f64::from(share.clamp(0.0, 1.0)) * duration)
    }

    fn pointer_down(&self, window: HWND, at: (i32, i32)) {
        self.pointer_moved(window, at);
        let part = self.part_at(window, at.0, at.1);
        self.pressed.set(part);
        if part == Some(Part::Seek) {
            self.scrub.set(self.seek_target(window, at.0));
            self.paint(window);
        }
        if part.is_some() {
            // SAFETY: plain call.
            unsafe { SetCapture(window) };
        }
    }

    fn pointer_up(&self, window: HWND, at: (i32, i32)) {
        let pressed = self.pressed.take();
        let target = self.scrub.take();
        // SAFETY: plain calls.
        unsafe {
            if GetCapture() == window {
                ReleaseCapture();
            }
        }
        if let Some(seconds) = target {
            // Until mpv is there, the bar would jump back.
            self.screen.update(|view| view.position = seconds);
            return self.send(window, Event::Seek { seconds });
        }
        let Some(part) = pressed.filter(|_| self.part_at(window, at.0, at.1) == pressed) else {
            return;
        };
        let event = match part {
            Part::Return => Event::Return,
            Part::Close => Event::Close,
            Part::Lock => return self.set_locked(window, true),
            Part::Back => Event::Skip { seconds: -10.0 },
            Part::Forward => Event::Skip { seconds: 10.0 },
            Part::Play => Event::TogglePlay,
            Part::Next => Event::Next,
            Part::Seek => return,
        };
        self.send(window, event);
    }

    /// The same keys as in the player of the app.
    fn key(&self, window: HWND, key: u16) {
        let event = match key {
            VK_SPACE => Event::TogglePlay,
            VK_LEFT => Event::Skip { seconds: -5.0 },
            VK_RIGHT => Event::Skip { seconds: 5.0 },
            VK_UP => Event::Louder { change: 0.05 },
            VK_DOWN => Event::Louder { change: -0.05 },
            VK_ESCAPE => Event::Return,
            _ => match u8::try_from(key).unwrap_or_default() {
                b'K' => Event::TogglePlay,
                b'J' => Event::Skip { seconds: -10.0 },
                b'L' => Event::Skip { seconds: 10.0 },
                b'M' => Event::ToggleMute,
                b'N' if self.screen.view().next => Event::Next,
                b'O' => Event::Return,
                _ => return,
            },
        };
        self.send(window, event);
    }

    fn view_changed(&self, window: HWND) {
        let aspect = layout::sane_aspect(self.screen.view().aspect);
        if (aspect - self.aspect.get()).abs() > 0.01 {
            self.aspect.set(aspect);
            let place = place_of(window);
            move_to(window, place.shaped(aspect).inside(nearest_area(place)));
        }
        if self.shown.get() {
            self.paint(window);
        }
    }

    /// The place is a convenience, so a failure does not matter.
    fn remember(&self, window: HWND) {
        let memory = Memory {
            place: place_of(window),
            locked: self.locked.get(),
        };
        if let Ok(text) = serde_json::to_vec(&memory) {
            let _ = std::fs::write(&self.memory, text);
        }
    }

    fn paint(&self, window: HWND) {
        let scale = scale_of(window);
        if self.locked.get() {
            return self.show(window, |canvas, context| {
                let text = if self.has_key.get() { key_name() } else { "" };
                let (text, width) = written(context, text, scale).unwrap_or_default();
                let at = paint::locked(canvas, width as f32, scale);
                if width > 0 {
                    canvas.text(at, &text, width);
                }
            });
        }
        let mut view = self.screen.view();
        if let Some(position) = self.scrub.get() {
            view.position = position;
        }
        let parts = self.parts(window);
        self.show(window, |canvas, context| {
            paint::controls(canvas, &parts, &view, self.hover.get(), scale);
            let time = format!(
                "{} / {}",
                layout::time(view.position),
                layout::time(view.duration)
            );
            if let Some((text, width)) = written(context, &time, scale).filter(|(_, w)| *w > 0) {
                let (x, bottom) = paint::time_at(canvas.height as f32, scale);
                let height = (text.len() / width) as i32;
                canvas.text((x, bottom - height), &text, width);
            }
        });
    }

    /// Puts what `draw` paints above the film.
    fn show(&self, window: HWND, draw: impl FnOnce(&mut Canvas<'_>, HDC)) {
        let (width, height) = client_size(window);
        let place = place_of(window);
        // SAFETY: everything that is created here is released again.
        unsafe {
            let context = CreateCompatibleDC(ptr::null_mut());
            if let Some(bitmap) = Bitmap::new(context, width, height) {
                let mut canvas = Canvas {
                    pixels: std::slice::from_raw_parts_mut(
                        bitmap.pixels,
                        width as usize * height as usize,
                    ),
                    width: width as usize,
                    height: height as usize,
                };
                draw(&mut canvas, context);
                let previous = SelectObject(context, bitmap.handle);
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                UpdateLayeredWindow(
                    self.overlay.get(),
                    ptr::null_mut(),
                    &POINT {
                        x: place.x,
                        y: place.y,
                    },
                    &SIZE {
                        cx: width,
                        cy: height,
                    },
                    context,
                    &POINT::default(),
                    0 as COLORREF,
                    &blend,
                    ULW_ALPHA,
                );
                SelectObject(context, previous);
                ShowWindow(self.overlay.get(), SW_SHOWNA);
            }
            DeleteDC(context);
        }
    }
}

struct Bitmap {
    handle: *mut core::ffi::c_void,
    pixels: *mut u32,
}

impl Bitmap {
    /// Rows from top to bottom, all zero at first.
    fn new(context: HDC, width: i32, height: i32) -> Option<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = ptr::null_mut();
        // SAFETY: `info` is complete and `pixels` writable.
        let handle = unsafe {
            CreateDIBSection(
                context,
                &info,
                DIB_RGB_COLORS,
                &mut pixels,
                ptr::null_mut(),
                0,
            )
        };
        (!handle.is_null() && !pixels.is_null()).then(|| Self {
            handle,
            pixels: pixels.cast(),
        })
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: created by this object and not selected any more.
        unsafe { DeleteObject(self.handle) };
    }
}

/// How strongly a text covers each pixel, and how wide it is. GDI knows no transparency, so
/// the text is written elsewhere in white on black first.
fn written(context: HDC, text: &str, scale: f32) -> Option<(Vec<u8>, usize)> {
    let (width, height) = ((160.0 * scale) as i32, (18.0 * scale) as i32);
    let bitmap = Bitmap::new(context, width, height)?;
    let text: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE::default();
    // SAFETY: the bitmap has as many pixels as asked for. What was selected before comes
    // back before anything is released.
    let covered: Vec<u8> = unsafe {
        let font = CreateFontW(
            (-12.0 * scale) as i32,
            0,
            0,
            0,
            FW_SEMIBOLD as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            0,
            windows_sys::w!("Segoe UI"),
        );
        let before = (
            SelectObject(context, bitmap.handle),
            SelectObject(context, font),
        );
        SetBkMode(context, TRANSPARENT as i32);
        SetTextColor(context, 0x00ff_ffff);
        GetTextExtentPoint32W(context, text.as_ptr(), text.len() as i32, &mut size);
        TextOutW(context, 0, 0, text.as_ptr(), text.len() as i32);
        GdiFlush();
        SelectObject(context, before.0);
        SelectObject(context, before.1);
        DeleteObject(font);
        std::slice::from_raw_parts(bitmap.pixels, width as usize * height as usize)
            .iter()
            .map(|pixel| (pixel >> 8) as u8)
            .collect()
    };
    let used = size.cx.clamp(0, width) as usize;
    let rows = covered.chunks_exact(width as usize);
    Some((rows.flat_map(|row| &row[..used]).copied().collect(), used))
}

/// What the keyboard says for [`LOCK_KEY`].
fn key_name() -> &'static str {
    const GERMAN: usize = 7;
    // SAFETY: plain call. The upper half is the keyboard, the lower one the language that is
    // typed on it. Ten bits are the language without its country.
    if (unsafe { GetKeyboardLayout(0) } as usize >> 16) & 0x3ff == GERMAN {
        "Strg+Alt+O"
    } else {
        "Ctrl+Alt+O"
    }
}

/// Where the pointer is on the screen right now.
fn pointer() -> (i32, i32) {
    let mut at = POINT::default();
    // SAFETY: `at` is writable.
    unsafe { GetCursorPos(&mut at) };
    (at.x, at.y)
}

fn to_client(window: HWND, x: i32, y: i32) -> (f32, f32) {
    let mut point = POINT { x, y };
    // SAFETY: `point` is writable.
    unsafe { ScreenToClient(window, &mut point) };
    (point.x as f32, point.y as f32)
}

fn to_screen(window: HWND, (x, y): (i32, i32)) -> (i32, i32) {
    let mut point = POINT { x, y };
    // SAFETY: `point` is writable.
    unsafe { ClientToScreen(window, &mut point) };
    (point.x, point.y)
}

fn hit(state: &State, window: HWND, x: i32, y: i32) -> u32 {
    let (width, height) = client_size(window);
    let edge = layout::edge_at(
        to_client(window, x, y),
        (width as f32, height as f32),
        BORDER * scale_of(window),
    );
    match edge {
        (-1, -1) => HTTOPLEFT,
        (0, -1) => HTTOP,
        (1, -1) => HTTOPRIGHT,
        (-1, 0) => HTLEFT,
        (1, 0) => HTRIGHT,
        (-1, 1) => HTBOTTOMLEFT,
        (0, 1) => HTBOTTOM,
        (1, 1) => HTBOTTOMRIGHT,
        _ if state.part_at(window, x, y).is_some() => HTCLIENT,
        // Everywhere else the window can be moved.
        _ => HTCAPTION,
    }
}

/// The edge that [`hit`] has found, `(0, 0)` for the whole window.
fn edge_of(hit: u32) -> Option<(i32, i32)> {
    Some(match hit {
        HTCAPTION => (0, 0),
        HTLEFT => (-1, 0),
        HTRIGHT => (1, 0),
        HTTOP => (0, -1),
        HTBOTTOM => (0, 1),
        HTTOPLEFT => (-1, -1),
        HTTOPRIGHT => (1, -1),
        HTBOTTOMLEFT => (-1, 1),
        HTBOTTOMRIGHT => (1, 1),
        _ => return None,
    })
}

/// Runs `task` with the state. `None` for the controls, which have none.
fn with_state<T>(window: HWND, task: impl FnOnce(&State) -> T) -> Option<T> {
    // SAFETY: the pointer comes from `Rc::into_raw` and stays valid until WM_NCDESTROY.
    // The extra reference keeps the state alive if `task` closes the window.
    let state = unsafe {
        let pointer = GetWindowLongPtrW(window, GWLP_USERDATA) as *const State;
        if pointer.is_null() {
            return None;
        }
        Rc::increment_strong_count(pointer);
        Rc::from_raw(pointer)
    };
    Some(task(&state))
}

extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: Windows passes the arguments of `CreateWindowExW`. For the window itself
        // that is the state, whose count goes up by the reference stored here.
        unsafe {
            let state = (*(lparam as *const CREATESTRUCTW)).lpCreateParams as *const State;
            if !state.is_null() {
                Rc::increment_strong_count(state);
                SetWindowLongPtrW(window, GWLP_USERDATA, state as isize);
            }
        }
    } else if message == WM_NCDESTROY {
        // SAFETY: gives back the reference from WM_NCCREATE exactly once.
        unsafe {
            let state = SetWindowLongPtrW(window, GWLP_USERDATA, 0) as *const State;
            if !state.is_null() {
                drop(Rc::from_raw(state));
            }
        }
    } else if let Some(Some(result)) = with_state(window, |state| {
        handle(state, window, message, wparam, lparam)
    }) {
        return result;
    }
    // SAFETY: passes on exactly what Windows has sent.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// `None` leaves the message to Windows.
fn handle(
    state: &State,
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    // Coordinates can be negative on a second monitor.
    let at = (i32::from(lparam as i16), i32::from((lparam >> 16) as i16));
    match message {
        // The film covers all of the window, there is no frame.
        WM_NCCALCSIZE if wparam != 0 => {}
        WM_NCHITTEST => return Some(hit(state, window, at.0, at.1) as LRESULT),
        WM_GETMINMAXINFO => {
            let (width, height) = layout::smallest(state.aspect.get(), scale_of(window));
            // SAFETY: Windows passes a writable structure.
            let info = unsafe { &mut *(lparam as *mut MINMAXINFO) };
            info.ptMinTrackSize = POINT {
                x: width,
                y: height,
            };
        }
        WM_WINDOWPOSCHANGED => {
            state.arrange(window);
            state.send(window, Event::Moved);
        }
        WM_HOTKEY => state.set_locked(window, !state.locked.get()),
        WM_DPICHANGED => {
            // SAFETY: Windows passes the suggested place.
            move_to(window, to_place(unsafe { &*(lparam as *const RECT) }));
            if let Some(drag) = state.drag.get() {
                state.drag_from(window, drag.edge);
            }
        }
        WM_NCLBUTTONDOWN => state.drag_from(window, edge_of(wparam as u32)?),
        WM_MOUSEMOVE => match state.drag.get() {
            Some(drag) if wparam as u32 & MK_LBUTTON != 0 => state.drag_on(window, drag),
            // Somebody else has got to know that the button is up.
            // SAFETY: plain call, the rest happens in WM_CAPTURECHANGED.
            Some(_) => unsafe {
                ReleaseCapture();
            },
            None => state.pointer_moved(window, to_screen(window, at)),
        },
        // Only these come with a place on the screen.
        WM_NCMOUSEMOVE => {
            state.pointer_moved(window, at);
            return None;
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => state.pointer_down(window, to_screen(window, at)),
        WM_LBUTTONUP => {
            if let Some(drag) = state.drag.get() {
                state.drag_on(window, drag);
            }
            state.pointer_up(window, to_screen(window, at));
        }
        WM_CAPTURECHANGED => {
            state.pressed.set(None);
            state.scrub.set(None);
            if state.drag.take().is_some() {
                state.remember(window);
            }
        }
        WM_NCLBUTTONDBLCLK if wparam as u32 == HTCAPTION => state.send(window, Event::Return),
        WM_MOUSEWHEEL => {
            let notches = f64::from((wparam >> 16) as i16) / 120.0;
            state.send(
                window,
                Event::Louder {
                    change: notches * 0.05,
                },
            );
        }
        WM_SETCURSOR if lparam as u32 & 0xffff == HTCLIENT => {
            let name = if state.hover.get().is_some() {
                IDC_HAND
            } else {
                IDC_ARROW
            };
            // SAFETY: the cursors are part of Windows and shared.
            unsafe { SetCursor(LoadCursorW(ptr::null_mut(), name)) };
            return Some(1);
        }
        WM_KEYDOWN => state.key(window, wparam as u16),
        WM_TIMER => state.tick(window),
        WM_VIEW => state.view_changed(window),
        WM_EVENTS => loop {
            // Not borrowed any more while the app does something about it.
            let event = state.events.borrow_mut().pop_front();
            let Some(event) = event else { break };
            (state.on_event)(event);
        },
        WM_CLOSE => state.send(window, Event::Close),
        _ => return None,
    }
    Some(0)
}
