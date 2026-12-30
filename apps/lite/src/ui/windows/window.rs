//! The main window: a normal window of Windows whose title bar belongs to the
//! page. Frame, shadow, rounded corners and snapping stay the ones of Windows.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, DC_BRUSH, DIB_RGB_COLORS, EndPaint, GetMonitorInfoW,
    GetStockObject, HDC, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    PAINTSTRUCT, ScreenToClient, SetBkColor, SetDCBrushColor, SetDIBitsToDevice, SetTextColor,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
    TrackMouseEvent, VK_BACK, VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_F, VK_F4, VK_F5, VK_F11,
    VK_HOME, VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB,
    VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    EN_CHANGE, GWL_STYLE, GetClientRect, GetMessageW, GetWindowLongPtrW, GetWindowPlacement,
    HTCAPTION, HTCLIENT, HTMAXBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_TOP, ICON_BIG, ICON_SMALL,
    IDC_ARROW, IDC_HAND, IDC_SIZEWE, IMAGE_ICON, IsIconic, IsZoomed, KillTimer, LR_SHARED,
    LoadCursorW, LoadIconW, LoadImageW, MINMAXINFO, MSG, NCCALCSIZE_PARAMS, PostMessageW,
    PostQuitMessage, RegisterClassW, SIZE_MINIMIZED, SM_CXPADDEDBORDER, SM_CXSMICON,
    SM_CYSIZEFRAME, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SendMessageW,
    SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos,
    ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WINDOWPLACEMENT, WM_ACTIVATE, WM_APP, WM_CHAR,
    WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_ENDSESSION, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE, WM_NCCALCSIZE, WM_NCCREATE,
    WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE,
    WM_NCMOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SETICON, WM_SIZE, WM_SYSKEYDOWN,
    WM_TIMER, WM_XBUTTONUP, WNDCLASSW, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::field;
use super::layer::bitmap_info;
use crate::app::App;
use crate::gfx::Buffer;
use crate::ui::window::{TIMERS, ask, drain, send, set_app, with_app};
use crate::ui::{Cursor, FieldEvent, Input, Key, KeyCode, Place, Timer, Zone, theme};

/// Sent by [`crate::jobs::Remote`] when finished work is waiting.
const WM_JOBS: u32 = WM_APP + 1;
const MIN_SIZE: (f32, f32) = (640.0, 440.0);
const START_SIZE: (f32, f32) = (1180.0, 760.0);

thread_local! {
    static FULLSCREEN: Cell<bool> = const { Cell::new(false) };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window(HWND);

impl Window {
    pub fn handle(self) -> HWND {
        self.0
    }

    /// The number other programs and threads know the window by.
    pub fn id(self) -> isize {
        self.0.0 as isize
    }

    /// Physical pixels per device independent pixel.
    pub fn scale(self) -> f32 {
        // SAFETY: a window that is gone gives 0.
        unsafe { GetDpiForWindow(self.0) }.max(96) as f32 / 96.0
    }

    /// Size of the content in physical pixels. `None` while minimised.
    pub fn size(self) -> Option<(i32, i32)> {
        let mut client = RECT::default();
        // SAFETY: `client` is writable.
        unsafe {
            if IsIconic(self.0).as_bool() || GetClientRect(self.0, &mut client).is_err() {
                return None;
            }
        }
        (client.right > 0 && client.bottom > 0).then_some((client.right, client.bottom))
    }

    pub fn invalidate(self, area: Option<Place>) {
        let area = area.map(|place| RECT {
            left: place.x,
            top: place.y,
            right: place.x + place.width,
            bottom: place.y + place.height,
        });
        // SAFETY: the pointer is valid during the call.
        unsafe {
            let area = area.as_ref().map(std::ptr::from_ref);
            let _ = InvalidateRect(Some(self.0), area, false);
        }
    }

    pub fn set_timer(self, timer: Timer, milliseconds: u32) {
        // SAFETY: plain call, the timer goes with the window.
        unsafe { SetTimer(Some(self.0), timer as usize, milliseconds, None) };
    }

    pub fn stop_timer(self, timer: Timer) {
        // SAFETY: plain call. An unknown timer is not a problem.
        let _ = unsafe { KillTimer(Some(self.0), timer as usize) };
    }

    pub fn capture(self, on: bool) {
        // SAFETY: plain calls.
        unsafe {
            if on {
                SetCapture(self.0);
            } else {
                let _ = ReleaseCapture();
            }
        }
    }

    /// Takes the keyboard away from the text fields.
    pub fn focus(self) {
        // SAFETY: plain call.
        let _ = unsafe { SetFocus(Some(self.0)) };
    }

    pub fn is_maximized(self) -> bool {
        // SAFETY: plain call.
        unsafe { IsZoomed(self.0) }.as_bool()
    }

    pub fn is_fullscreen(self) -> bool {
        FULLSCREEN.get()
    }

    pub fn minimize(self) {
        // SAFETY: plain call.
        let _ = unsafe { ShowWindow(self.0, SW_MINIMIZE) };
    }

    pub fn toggle_maximized(self) {
        let command = if self.is_maximized() {
            SW_RESTORE
        } else {
            SW_MAXIMIZE
        };
        // SAFETY: plain call.
        let _ = unsafe { ShowWindow(self.0, command) };
    }

    /// Also when it was minimised.
    pub fn show_in_front(self) {
        // SAFETY: plain calls.
        unsafe {
            if IsIconic(self.0).as_bool() {
                let _ = ShowWindow(self.0, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.0);
        }
    }

    pub fn hide(self) {
        // SAFETY: plain call.
        let _ = unsafe { ShowWindow(self.0, windows::Win32::UI::WindowsAndMessaging::SW_HIDE) };
    }

    pub fn destroy(self) {
        // SAFETY: called on the thread of the window.
        let _ = unsafe { DestroyWindow(self.0) };
    }

    pub fn set_title(self, title: &str) {
        // SAFETY: plain call.
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(self.0, &HSTRING::from(title))
        };
    }

    /// Covers the whole monitor, or returns to the previous place.
    pub fn set_fullscreen(self, on: bool) {
        thread_local! {
            static BEFORE: Cell<WINDOWPLACEMENT> = Cell::new(WINDOWPLACEMENT::default());
        }
        if on == self.is_fullscreen() {
            return;
        }
        FULLSCREEN.set(on);
        let frame = WS_OVERLAPPEDWINDOW.0 as isize;
        // SAFETY: all structures carry their size, the window exists.
        unsafe {
            let style = GetWindowLongPtrW(self.0, GWL_STYLE);
            if on {
                let mut before = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                let _ = GetWindowPlacement(self.0, &mut before);
                BEFORE.set(before);
                let area = self.monitor_area();
                SetWindowLongPtrW(self.0, GWL_STYLE, style & !frame);
                let _ = SetWindowPos(
                    self.0,
                    Some(HWND_TOP),
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
            } else {
                SetWindowLongPtrW(self.0, GWL_STYLE, style | frame);
                let _ = SetWindowPlacement(self.0, &BEFORE.get());
                let _ = SetWindowPos(
                    self.0,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
            }
        }
    }

    fn monitor_area(self) -> RECT {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` carries its size.
        unsafe {
            let monitor = MonitorFromWindow(self.0, MONITOR_DEFAULTTONEAREST);
            let _ = GetMonitorInfoW(monitor, &mut info);
        }
        info.rcMonitor
    }

    /// From screen coordinates in physical pixels.
    fn point(self, x: i32, y: i32) -> (f32, f32) {
        let mut point = POINT { x, y };
        // SAFETY: `point` is writable.
        let _ = unsafe { ScreenToClient(self.0, &mut point) };
        self.scaled(point.x, point.y)
    }

    fn scaled(self, x: i32, y: i32) -> (f32, f32) {
        let scale = self.scale();
        (x as f32 / scale, y as f32 / scale)
    }
}

/// Tells the window from any thread that jobs are waiting.
pub fn wake(window: isize) {
    // SAFETY: posting to a window that is gone fails without harm.
    let _ = unsafe { PostMessageW(Some(HWND(window as _)), WM_JOBS, WPARAM(0), LPARAM(0)) };
}

pub fn shift_down() -> bool {
    down(VK_SHIFT.0)
}

fn down(key: u16) -> bool {
    // SAFETY: plain call.
    unsafe { GetKeyState(i32::from(key)) < 0 }
}

/// Opens the window and runs until it is closed.
pub fn run(title: &str, start: impl FnOnce(Window) -> crate::Result<App>) -> crate::Result<()> {
    // SAFETY: first call on this thread. COM stays until the process ends.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    // SAFETY: the class is complete, handles are checked by `?`.
    let window = unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = w!("MaggiStreamLite");
        RegisterClassW(&WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &HSTRING::from(title),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            windows::Win32::UI::WindowsAndMessaging::CW_USEDEFAULT,
            windows::Win32::UI::WindowsAndMessaging::CW_USEDEFAULT,
            100,
            100,
            None,
            None,
            Some(instance),
            None,
        )?;
        decorate(window);
        Window(window)
    };
    let app = start(window)?;
    set_app(Some(app));
    send(Input::Resized);
    // SAFETY: a standard message loop.
    unsafe {
        let _ = ShowWindow(window.0, SW_SHOW);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    set_app(None);
    Ok(())
}

/// Size, dark frame and icons. None of it is worth failing for.
///
/// # Safety
/// `window` must be a window of this thread.
unsafe fn decorate(window: HWND) {
    let dark = 1_i32;
    let border = COLORREF(theme::LINE.bgr());
    let area = Window(window).monitor_area();
    let scale = Window(window).scale();
    let width = ((START_SIZE.0 * scale) as i32).min(area.right - area.left);
    let height = ((START_SIZE.1 * scale) as i32).min(area.bottom - area.top);
    // SAFETY: attribute pointers and sizes match, see also the contract above.
    unsafe {
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            size_of_val(&dark) as u32,
        );
        // Windows 10 does not know this one.
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_BORDER_COLOR,
            (&raw const border).cast(),
            size_of_val(&border) as u32,
        );
        let _ = SetWindowPos(
            window,
            None,
            area.left + (area.right - area.left - width) / 2,
            area.top + (area.bottom - area.top - height) / 2,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        let number = PCWSTR(std::ptr::without_provenance(1));
        if let Ok(icon) = LoadIconW(Some(module.into()), number) {
            SendMessageW(
                window,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(icon.0 as isize)),
            );
        }
        let small = metric(window, SM_CXSMICON);
        if let Ok(icon) = LoadImageW(
            Some(module.into()),
            number,
            IMAGE_ICON,
            small,
            small,
            LR_SHARED,
        ) {
            SendMessageW(
                window,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(icon.0 as isize)),
            );
        }
    }
}

fn metric(
    window: HWND,
    index: windows::Win32::UI::WindowsAndMessaging::SYSTEM_METRICS_INDEX,
) -> i32 {
    // SAFETY: plain calls.
    unsafe { GetSystemMetricsForDpi(index, GetDpiForWindow(window).max(96)) }
}

/// Thickness of the invisible frame that resizes the window.
fn resize_border(window: HWND) -> i32 {
    metric(window, SM_CYSIZEFRAME) + metric(window, SM_CXPADDEDBORDER)
}

extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let this = Window(window);
    // Coordinates can be negative on a second monitor.
    let x = i32::from(lparam.0 as i16);
    let y = i32::from((lparam.0 >> 16) as i16);
    let high = (wparam.0 >> 16) as u16;
    // SAFETY: passes on exactly what Windows has sent.
    let default = || unsafe { DefWindowProcW(window, message, wparam, lparam) };
    match message {
        WM_NCCREATE => {
            // SAFETY: Windows passes the arguments of `CreateWindowExW`.
            debug_assert!(!unsafe { (*(lparam.0 as *const CREATESTRUCTW)).lpszClass }.is_null());
            return default();
        }
        WM_NCCALCSIZE if wparam.0 != 0 => {
            if FULLSCREEN.get() {
                return LRESULT(0);
            }
            // SAFETY: for a true `wparam` this is what `lparam` points to.
            let client = unsafe { &mut (*(lparam.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0] };
            let top = client.top;
            let result = default();
            // Only the title bar goes. A maximised window reaches beyond the
            // screen by the thickness of its frame.
            client.top = top
                + if this.is_maximized() {
                    resize_border(window)
                } else {
                    0
                };
            return result;
        }
        WM_NCHITTEST => {
            let result = default();
            if result.0 as u32 != HTCLIENT {
                return result;
            }
            return LRESULT(hit(this, x, y) as isize);
        }
        WM_GETMINMAXINFO => {
            let scale = this.scale();
            // SAFETY: Windows passes a writable structure.
            let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
            info.ptMinTrackSize = POINT {
                x: (MIN_SIZE.0 * scale) as i32,
                y: (MIN_SIZE.1 * scale) as i32,
            };
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => paint(this),
        WM_SIZE => {
            if wparam.0 as u32 != SIZE_MINIMIZED {
                send(Input::Resized);
            }
        }
        WM_MOVE => send(Input::Moved),
        WM_DPICHANGED => {
            // SAFETY: Windows passes the suggested place.
            unsafe {
                let area = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    window,
                    None,
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            send(Input::DisplayChanged);
        }
        WM_DISPLAYCHANGE => send(Input::DisplayChanged),
        WM_ACTIVATE => send(Input::Activated(wparam.0 & 0xffff != 0)),
        WM_MOUSEMOVE => {
            track_leave(window, false);
            send(Input::PointerMoved(this.scaled(x, y)));
        }
        WM_NCMOUSEMOVE => {
            track_leave(window, true);
            send(Input::PointerMoved(this.point(x, y)));
            return default();
        }
        WM_MOUSELEAVE | WM_NCMOUSELEAVE => send(Input::PointerLeft),
        WM_LBUTTONDOWN => send(Input::PointerDown(this.scaled(x, y))),
        WM_LBUTTONUP => send(Input::PointerUp(this.scaled(x, y))),
        WM_LBUTTONDBLCLK => send(Input::DoubleClick(this.scaled(x, y))),
        WM_RBUTTONUP => send(Input::RightClick(this.scaled(x, y))),
        WM_XBUTTONUP if high == 1 => send(Input::Back),
        // Windows would draw its own button here.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wparam.0 as u32 == HTMAXBUTTON => {
            send(Input::PointerDown(this.point(x, y)));
        }
        WM_NCLBUTTONUP if wparam.0 as u32 == HTMAXBUTTON => {
            send(Input::PointerUp(this.point(x, y)));
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let notches = f32::from(high as i16) / 120.0;
            let sideways = message == WM_MOUSEHWHEEL;
            send(Input::Wheel {
                at: this.point(x, y),
                notches: if sideways { notches } else { -notches },
                horizontal: sideways || shift_down(),
            });
        }
        WM_SETCURSOR if lparam.0 as u32 & 0xffff == HTCLIENT => {
            set_cursor(ask(App::cursor).unwrap_or(Cursor::Arrow));
            return LRESULT(1);
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            send(Input::Key(Key {
                code: key_code(wparam.0 as u16),
                control: down(VK_CONTROL.0),
                shift: shift_down(),
                alt: down(VK_MENU.0),
            }));
            // Alt+F4 and Alt+Space.
            return default();
        }
        WM_CHAR => {
            if let Some(character) = char::from_u32(wparam.0 as u32).filter(|c| !c.is_control()) {
                send(Input::Character(character));
            }
        }
        WM_COMMAND if u32::from(high) == EN_CHANGE => {
            if let Some(field) = field::from_id(wparam.0 & 0xffff) {
                send(Input::Field(field, FieldEvent::Changed));
            }
        }
        WM_CTLCOLOREDIT => {
            let context = HDC(wparam.0 as _);
            // SAFETY: the field passes its own device context.
            unsafe {
                SetTextColor(context, COLORREF(theme::TEXT.bgr()));
                SetBkColor(context, COLORREF(theme::BG.bgr()));
                SetDCBrushColor(context, COLORREF(theme::BG.bgr()));
                return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
            }
        }
        WM_TIMER => {
            if let Some(timer) = TIMERS.into_iter().find(|t| *t as usize == wparam.0) {
                send(Input::Timer(timer));
            }
        }
        WM_JOBS => send(Input::Jobs),
        WM_CLOSE => send(Input::Close),
        WM_ENDSESSION if wparam.0 != 0 => send(Input::Close),
        // SAFETY: plain call.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return default(),
    }
    LRESULT(0)
}

fn key_code(key: u16) -> KeyCode {
    [
        (VK_BACK, KeyCode::Back),
        (VK_DOWN, KeyCode::Down),
        (VK_END, KeyCode::End),
        (VK_ESCAPE, KeyCode::Escape),
        (VK_F, KeyCode::F),
        (VK_F4, KeyCode::F4),
        (VK_F5, KeyCode::F5),
        (VK_F11, KeyCode::F11),
        (VK_HOME, KeyCode::Home),
        (VK_LEFT, KeyCode::Left),
        (VK_NEXT, KeyCode::PageDown),
        (VK_PRIOR, KeyCode::PageUp),
        (VK_RETURN, KeyCode::Return),
        (VK_RIGHT, KeyCode::Right),
        (VK_SPACE, KeyCode::Space),
        (VK_TAB, KeyCode::Tab),
        (VK_UP, KeyCode::Up),
    ]
    .into_iter()
    .find(|(code, _)| code.0 == key)
    .map_or(KeyCode::Other, |(_, code)| code)
}

fn hit(window: Window, x: i32, y: i32) -> u32 {
    let border = resize_border(window.0);
    if !window.is_maximized() && !window.is_fullscreen() {
        let mut origin = POINT::default();
        // SAFETY: `origin` is writable.
        let _ = unsafe { ClientToScreen(window.0, &mut origin) };
        let width = window.size().map_or(0, |(width, _)| width);
        if y - origin.y < border / 2 {
            return if x - origin.x < border {
                HTTOPLEFT
            } else if x - origin.x >= width - border {
                HTTOPRIGHT
            } else {
                HTTOP
            };
        }
    }
    let point = window.point(x, y);
    match ask(|app| app.zone(point)).unwrap_or(Zone::Content) {
        Zone::Content => HTCLIENT,
        Zone::Caption => HTCAPTION,
        Zone::MaximizeButton => HTMAXBUTTON,
    }
}

fn track_leave(window: HWND, outside_client: bool) {
    let mut request = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: if outside_client {
            TME_LEAVE | TME_NONCLIENT
        } else {
            TME_LEAVE
        },
        hwndTrack: window,
        dwHoverTime: 0,
    };
    // SAFETY: `request` carries its size.
    let _ = unsafe { TrackMouseEvent(&mut request) };
}

pub fn set_cursor(cursor: Cursor) {
    let name = match cursor {
        Cursor::Arrow => Some(IDC_ARROW),
        Cursor::Hand => Some(IDC_HAND),
        Cursor::Resize => Some(IDC_SIZEWE),
        Cursor::Hidden => None,
    };
    // SAFETY: the cursors are part of Windows and shared.
    unsafe { SetCursor(name.and_then(|name| LoadCursorW(None, name).ok())) };
}

/// Copies finished pictures into the window during a paint.
pub struct Painter(HDC);

impl Painter {
    pub fn show(&self, area: Place, buffer: &Buffer) {
        let info = bitmap_info(area.width, area.height);
        let (width, height) = (area.width as u32, area.height as u32);
        // Without memory the old content stays.
        let _ = buffer.read(|rows| {
            // SAFETY: `rows` are as many as `info` announces.
            unsafe {
                SetDIBitsToDevice(
                    self.0,
                    area.x,
                    area.y,
                    width,
                    height,
                    0,
                    0,
                    0,
                    height,
                    rows.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                )
            };
        });
    }
}

fn paint(window: Window) {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: every `BeginPaint` is followed by its `EndPaint`.
    unsafe {
        let context = BeginPaint(window.0, &mut paint);
        let dirty = paint.rcPaint;
        let area = Place {
            x: dirty.left,
            y: dirty.top,
            width: dirty.right - dirty.left,
            height: dirty.bottom - dirty.top,
        };
        let drawn = with_app(|app| app.paint_page(&Painter(context), area)).is_some();
        let _ = EndPaint(window.0, &paint);
        if !drawn {
            window.invalidate(Some(area));
        }
    }
    // Drawing may have caused events.
    drain();
}
