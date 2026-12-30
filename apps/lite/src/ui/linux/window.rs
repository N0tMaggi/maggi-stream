//! The main window. Its title bar belongs to the page, moving and resizing are
//! left to the window manager.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::properties::{WmHints, WmSizeHints, WmSizeHintsSpecification};
use x11rb::protocol::Event;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{
    AtomEnum, ButtonPressEvent, ChangeWindowAttributesAux, ClientMessageEvent, ConnectionExt as _,
    CreateWindowAux, Cursor as CursorId, EventMask, Gcontext, KeyButMask, KeyPressEvent,
    NotifyDetail, NotifyMode, PropMode, Rectangle, Window as WindowId,
};
use x11rb::wrapper::ConnectionExt as _;

use super::display::{Display, display};
use super::keyboard::{Keyboard, key_code};
use super::{clipboard, field, layer};
use crate::Result;
use crate::app::App;
use crate::gfx::{Buffer, decode_cover};
use crate::ui::window::{ask, drain, send, set_app, with_app};
use crate::ui::{Cursor, Input, Key, Place, Timer, Zone, theme};

const CLASS: &[u8] = b"maggi-stream-lite\0maggi-stream-lite\0";
const LOGO: &[u8] = include_bytes!("../../../assets/logo.png");
const MIN_SIZE: (f32, f32) = (640.0, 440.0);
const START_SIZE: (f32, f32) = (1180.0, 760.0);
/// Width of the edges that resize the window.
const EDGE: f32 = 5.0;
/// Two clicks within this time and distance are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
const SAME_PLACE: f32 = 4.0;

/// Wakes the window thread, see [`wake`].
static ALARM: AtomicI32 = AtomicI32::new(-1);

/// What the window manager and the pointer did last.
struct State {
    size: Cell<(i32, i32)>,
    dirty: Cell<Option<Place>>,
    fullscreen: Cell<bool>,
    maximized: Cell<bool>,
    hidden: Cell<bool>,
    active: Cell<bool>,
    ended: Cell<bool>,
    timers: RefCell<Vec<(Timer, Instant, Duration)>>,
    cursors: RefCell<Vec<(&'static str, CursorId)>>,
    cursor: Cell<&'static str>,
    window: Cell<WindowId>,
    /// Where the button went down on the title bar.
    grip: Cell<Option<(i16, i16)>>,
    click: Cell<Option<(Instant, (f32, f32))>>,
}

thread_local! {
    static STATE: State = State {
        size: Cell::new((0, 0)),
        dirty: Cell::new(None),
        fullscreen: Cell::new(false),
        maximized: Cell::new(false),
        hidden: Cell::new(false),
        active: Cell::new(false),
        ended: Cell::new(false),
        timers: RefCell::default(),
        cursors: RefCell::default(),
        cursor: Cell::new(""),
        window: Cell::new(x11rb::NONE),
        grip: Cell::new(None),
        click: Cell::new(None),
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window(WindowId);

impl Window {
    pub fn window(self) -> WindowId {
        self.0
    }

    /// The number other programs and threads know the window by.
    pub fn id(self) -> isize {
        self.0 as isize
    }

    /// Physical pixels per device independent pixel.
    pub fn scale(self) -> f32 {
        display().scale.get()
    }

    /// Size of the content in physical pixels. `None` while minimised.
    pub fn size(self) -> Option<(i32, i32)> {
        STATE.with(|state| (!state.hidden.get()).then(|| state.size.get()))
    }

    pub fn invalidate(self, area: Option<Place>) {
        STATE.with(|state| {
            let (width, height) = state.size.get();
            let area = area.unwrap_or(Place {
                x: 0,
                y: 0,
                width,
                height,
            });
            let (left, top) = (area.x.max(0), area.y.max(0));
            let right = (area.x + area.width).min(width);
            let bottom = (area.y + area.height).min(height);
            if left < right && top < bottom {
                let area = Place {
                    x: left,
                    y: top,
                    width: right - left,
                    height: bottom - top,
                };
                let before = state.dirty.get();
                state
                    .dirty
                    .set(Some(before.map_or(area, |b| union(b, area))));
            }
        });
    }

    pub fn set_timer(self, timer: Timer, milliseconds: u32) {
        let interval = Duration::from_millis(milliseconds.into());
        STATE.with(|state| {
            let mut timers = state.timers.borrow_mut();
            timers.retain(|(known, ..)| *known != timer);
            timers.push((timer, Instant::now() + interval, interval));
        });
    }

    pub fn stop_timer(self, timer: Timer) {
        STATE.with(|state| {
            state
                .timers
                .borrow_mut()
                .retain(|(known, ..)| *known != timer);
        });
    }

    /// Nothing to do: X11 keeps the pointer until the button is up again.
    pub fn capture(self, _on: bool) {}

    /// Takes the keyboard away from the text fields.
    pub fn focus(self) {
        field::focus(None);
    }

    pub fn is_maximized(self) -> bool {
        STATE.with(|state| state.maximized.get())
    }

    pub fn is_fullscreen(self) -> bool {
        STATE.with(|state| state.fullscreen.get())
    }

    pub fn minimize(self) {
        const ICONIC: u32 = 3;
        let kind = display().atoms.WM_CHANGE_STATE;
        self.tell_manager(kind, [ICONIC, 0, 0, 0, 0]);
    }

    pub fn toggle_maximized(self) {
        const TOGGLE: u32 = 2;
        let atoms = display().atoms;
        self.tell_manager(
            atoms._NET_WM_STATE,
            [
                TOGGLE,
                atoms._NET_WM_STATE_MAXIMIZED_HORZ,
                atoms._NET_WM_STATE_MAXIMIZED_VERT,
                1,
                0,
            ],
        );
    }

    pub fn hide(self) {
        let _ = display().connection.unmap_window(self.0);
    }

    pub fn destroy(self) {
        STATE.with(|state| state.ended.set(true));
    }

    pub fn set_title(self, title: &str) {
        let display = display();
        let text = title.as_bytes();
        for (property, kind) in [
            (display.atoms._NET_WM_NAME, display.atoms.UTF8_STRING),
            (AtomEnum::WM_NAME.into(), AtomEnum::STRING.into()),
        ] {
            let mode = PropMode::REPLACE;
            let _ = display
                .connection
                .change_property8(mode, self.0, property, kind, text);
        }
    }

    /// Only films in a window of their own need it, which Linux does not have.
    pub fn show_in_front(self) {}

    /// Covers the whole monitor, or returns to the previous place.
    pub fn set_fullscreen(self, on: bool) {
        if STATE.with(|state| state.fullscreen.replace(on)) != on {
            let atoms = display().atoms;
            let action = u32::from(on);
            self.tell_manager(
                atoms._NET_WM_STATE,
                [action, atoms._NET_WM_STATE_FULLSCREEN, 0, 1, 0],
            );
        }
    }

    fn tell_manager(self, kind: u32, data: [u32; 5]) {
        let display = display();
        let event = ClientMessageEvent::new(32, self.0, kind, data);
        let mask = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT;
        let _ = display
            .connection
            .send_event(false, display.root, mask, event);
    }

    /// Lets the window manager move or resize the window until the button is up.
    fn start_moving(self, root: (i16, i16), direction: u32) {
        let display = display();
        let _ = display.connection.ungrab_pointer(x11rb::CURRENT_TIME);
        let (x, y) = (i32::from(root.0) as u32, i32::from(root.1) as u32);
        self.tell_manager(display.atoms._NET_WM_MOVERESIZE, [x, y, direction, 1, 1]);
    }

    fn scaled(self, x: i16, y: i16) -> (f32, f32) {
        let scale = self.scale();
        (f32::from(x) / scale, f32::from(y) / scale)
    }

    /// The edge under a point as the window manager counts them, and its cursor.
    fn edge(self, (x, y): (f32, f32)) -> Option<(u32, &'static str)> {
        if self.is_maximized() || self.is_fullscreen() {
            return None;
        }
        let (width, height) = self.size()?;
        let (width, height) = (width as f32 / self.scale(), height as f32 / self.scale());
        let side = |at: f32, size: f32, reach: f32| match at {
            at if at < reach => 0,
            at if at >= size - reach => 2,
            _ => 1,
        };
        if side(x, width, EDGE) == 1 && side(y, height, EDGE) == 1 {
            return None;
        }
        // Corners are easier to hit than their two pixels.
        let corner = 3.0 * EDGE;
        match (side(x, width, corner), side(y, height, corner)) {
            (0, 0) => Some((0, "top_left_corner")),
            (1, 0) => Some((1, "top_side")),
            (2, 0) => Some((2, "top_right_corner")),
            (2, 1) => Some((3, "right_side")),
            (2, 2) => Some((4, "bottom_right_corner")),
            (1, 2) => Some((5, "bottom_side")),
            (0, 2) => Some((6, "bottom_left_corner")),
            _ => Some((7, "left_side")),
        }
    }
}

fn union(a: Place, b: Place) -> Place {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Place {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

/// Tells the window from any thread that jobs are waiting.
pub fn wake(_window: isize) {
    let one = 1_u64.to_ne_bytes();
    // SAFETY: writes 8 bytes. The alarm is never closed.
    unsafe { libc::write(ALARM.load(Ordering::Relaxed), one.as_ptr().cast(), 8) };
}

/// Opens the window and runs until it is closed.
pub fn run(title: &str, start: impl FnOnce(Window) -> Result<App>) -> Result<()> {
    super::limit_memory();
    // SAFETY: plain call, the result is checked.
    let alarm = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
    if alarm < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    ALARM.store(alarm, Ordering::Relaxed);

    let display = super::display::open()?;
    let window = create(&display, title)?;
    let context = display.create_context(window.0)?;
    let mut keyboard = Keyboard::load(&display.connection)?;
    let app = start(window)?;
    set_app(Some(app));
    display.connection.map_window(window.0)?;
    send(Input::Resized);

    let ended = || STATE.with(|state| state.ended.get());
    let mut events = VecDeque::new();
    while !ended() {
        while let Some(event) = display.connection.poll_for_event()? {
            events.push_back(event);
        }
        while let Some(event) = events.pop_front() {
            // Only the last of many movements counts.
            let outdated = matches!(
                (&event, events.front()),
                (Event::MotionNotify(this), Some(Event::MotionNotify(next)))
                    if this.event == next.event
            );
            if !outdated {
                handle(window, &mut keyboard, event);
            }
        }
        fire_timers();
        if !ended() {
            paint(window, context);
            display.connection.flush()?;
            // Some may have arrived together with replies while painting.
            events.extend(display.connection.poll_for_event()?);
            if events.is_empty() {
                wait(&display, alarm);
            }
        }
    }
    set_app(None);
    display.connection.destroy_window(window.0)?;
    display.connection.flush()?;
    Ok(())
}

fn create(display: &Display, title: &str) -> Result<Window> {
    let events = EventMask::EXPOSURE
        | EventMask::STRUCTURE_NOTIFY
        | EventMask::PROPERTY_CHANGE
        | EventMask::FOCUS_CHANGE
        | EventMask::KEY_PRESS
        | EventMask::BUTTON_PRESS
        | EventMask::BUTTON_RELEASE
        | EventMask::POINTER_MOTION
        | EventMask::LEAVE_WINDOW;
    let connection = &display.connection;
    let aux = CreateWindowAux::new().background_pixel(theme::BG.pixel());
    let id = display.create_window(display.root, display.opaque, events, aux)?;
    let window = Window(id);
    STATE.with(|state| state.window.set(id));

    let scale = display.scale.get();
    let area = monitor(display);
    let width = ((START_SIZE.0 * scale) as i32).min(area.width);
    let height = ((START_SIZE.1 * scale) as i32).min(area.height);
    let x = area.x + (area.width - width) / 2;
    let y = area.y + (area.height - height) / 2;
    let size = x11rb::protocol::xproto::ConfigureWindowAux::new()
        .x(x)
        .y(y)
        .width(width as u32)
        .height(height as u32);
    connection.configure_window(id, &size)?;
    STATE.with(|state| state.size.set((width, height)));

    let atoms = &display.atoms;
    window.set_title(title);
    let hints = WmSizeHints {
        position: Some((WmSizeHintsSpecification::ProgramSpecified, x, y)),
        min_size: Some(((MIN_SIZE.0 * scale) as i32, (MIN_SIZE.1 * scale) as i32)),
        ..Default::default()
    };
    hints.set_normal_hints(connection, id)?;
    let hints = WmHints {
        input: Some(true),
        ..Default::default()
    };
    hints.set(connection, id)?;
    let mode = PropMode::REPLACE;
    connection.change_property8(mode, id, AtomEnum::WM_CLASS, AtomEnum::STRING, CLASS)?;
    let protocols = [atoms.WM_DELETE_WINDOW, atoms._NET_WM_PING];
    connection.change_property32(mode, id, atoms.WM_PROTOCOLS, AtomEnum::ATOM, &protocols)?;
    // Only the second value counts: no decorations.
    let motif = atoms._MOTIF_WM_HINTS;
    connection.change_property32(mode, id, motif, motif, &[2, 0, 0, 0, 0])?;
    for (property, value) in [
        (atoms._NET_WM_PID, std::process::id()),
        // The controls over a film in full screen have to be blended.
        (atoms._NET_WM_BYPASS_COMPOSITOR, 2),
    ] {
        connection.change_property32(mode, id, property, AtomEnum::CARDINAL, &[value])?;
    }
    if let Ok(host) = std::fs::read("/proc/sys/kernel/hostname") {
        let (name, kind) = (AtomEnum::WM_CLIENT_MACHINE, AtomEnum::STRING);
        connection.change_property8(mode, id, name, kind, host.trim_ascii())?;
    }
    if let Ok(logo) = decode_cover(LOGO, 64, 64) {
        let mut icon = vec![logo.width, logo.height];
        let pixels = logo.data.as_chunks::<4>().0;
        icon.extend(pixels.iter().map(|pixel| u32::from_le_bytes(*pixel)));
        connection.change_property32(mode, id, atoms._NET_WM_ICON, AtomEnum::CARDINAL, &icon)?;
    }
    // Tells when the scale changes.
    let aux = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    connection.change_window_attributes(display.root, &aux)?;
    Ok(window)
}

/// The first monitor.
fn monitor(display: &Display) -> Place {
    let connection = &display.connection;
    let monitors = connection.randr_get_monitors(display.root, true);
    let monitors = monitors.ok().and_then(|cookie| cookie.reply().ok());
    monitors
        .and_then(|reply| {
            let first = reply.monitors.iter().find(|monitor| monitor.primary);
            first.or(reply.monitors.first()).cloned()
        })
        .map_or(
            Place {
                x: 0,
                y: 0,
                width: 1280,
                height: 720,
            },
            |monitor| Place {
                x: monitor.x.into(),
                y: monitor.y.into(),
                width: monitor.width.into(),
                height: monitor.height.into(),
            },
        )
}

/// Sleeps until there is an event, a job or a timer.
fn wait(display: &Display, alarm: i32) {
    use std::os::fd::AsRawFd;
    let next = STATE.with(|state| {
        let timers = state.timers.borrow();
        timers.iter().map(|(_, at, _)| *at).min()
    });
    let pause = next.map_or(-1, |at| {
        let left = at.saturating_duration_since(Instant::now());
        // Rounded up, or the last millisecond would be spent awake.
        left.as_micros().div_ceil(1000).min(60_000) as i32
    });
    let mut sources = [display.connection.stream().as_raw_fd(), alarm].map(|fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    });
    // SAFETY: the array has two entries and outlives the call.
    unsafe { libc::poll(sources.as_mut_ptr(), 2, pause) };
    if sources[1].revents != 0 {
        let mut count = [0_u8; 8];
        // SAFETY: reads at most 8 bytes.
        unsafe { libc::read(alarm, count.as_mut_ptr().cast(), 8) };
        send(Input::Jobs);
    }
}

fn fire_timers() {
    let now = Instant::now();
    let due: Vec<Timer> = STATE.with(|state| {
        let mut timers = state.timers.borrow_mut();
        let due = timers.iter_mut().filter(|(_, at, _)| *at <= now);
        due.map(|(timer, at, interval)| {
            *at = now + *interval;
            *timer
        })
        .collect()
    });
    for timer in due {
        // One timer may stop another.
        let runs = STATE.with(|state| {
            let timers = state.timers.borrow();
            timers.iter().any(|(known, ..)| *known == timer)
        });
        if runs {
            send(Input::Timer(timer));
        }
    }
}

fn handle(window: Window, keyboard: &mut Keyboard, event: Event) {
    let display = display();
    let atoms = &display.atoms;
    match event {
        Event::Expose(event) if event.window == window.0 => window.invalidate(Some(Place {
            x: event.x.into(),
            y: event.y.into(),
            width: event.width.into(),
            height: event.height.into(),
        })),
        Event::Expose(event) => {
            if let Some(field) = field::find(event.window) {
                field::repaint(field);
            }
        }
        Event::ConfigureNotify(event) if event.window == window.0 => {
            configured(window, (event.width.into(), event.height.into()));
        }
        Event::PropertyNotify(event) if event.window == window.0 => {
            if event.atom == atoms._NET_WM_STATE {
                read_state(window);
            }
        }
        Event::PropertyNotify(event) => {
            if event.atom == u32::from(AtomEnum::RESOURCE_MANAGER) && display.read_scale() {
                STATE.with(|state| state.cursors.take());
                send(Input::DisplayChanged);
            }
        }
        Event::FocusIn(event) => focused(window, event.mode, event.detail, true),
        Event::FocusOut(event) => focused(window, event.mode, event.detail, false),
        Event::KeyPress(event) => key(window, keyboard, &event),
        Event::MappingNotify(_) => keyboard.reload(&display.connection),
        Event::ButtonPress(event) if event.event == window.0 => pressed(window, &event),
        Event::ButtonPress(event) => {
            if let Some(field) = field::find(event.event) {
                pressed_field(window, field, &event);
            }
        }
        Event::ButtonRelease(event) if event.event == window.0 => {
            let point = window.scaled(event.event_x, event.event_y);
            let on_title = STATE.with(|state| state.grip.take()).is_some();
            match event.detail {
                1 if !on_title => send(Input::PointerUp(point)),
                3 => send(Input::RightClick(point)),
                8 => send(Input::Back),
                _ => {}
            }
        }
        Event::MotionNotify(event) if event.event == window.0 => {
            let root = (event.root_x, event.root_y);
            moved(window, (event.event_x, event.event_y), root);
        }
        Event::MotionNotify(event) => {
            if let Some(field) = field::find(event.event) {
                field::point(field, event.event_x, true);
            }
        }
        Event::LeaveNotify(event) => {
            if event.mode == NotifyMode::NORMAL && event.detail != NotifyDetail::INFERIOR {
                send(Input::PointerLeft);
            }
        }
        Event::SelectionNotify(event) => {
            if let Some(text) = clipboard::pasted(window, event.property) {
                field::pasted(&text);
            }
        }
        Event::SelectionRequest(event) => {
            // The other program gives up on its own.
            let _ = clipboard::answer(&event);
        }
        Event::ClientMessage(event) if event.type_ == atoms.WM_PROTOCOLS => {
            let protocol = event.data.as_data32()[0];
            if protocol == atoms.WM_DELETE_WINDOW {
                send(Input::Close);
            } else if protocol == atoms._NET_WM_PING {
                let mut answer = event;
                answer.window = display.root;
                let mask = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT;
                let _ = display
                    .connection
                    .send_event(false, display.root, mask, answer);
            }
        }
        _ => {}
    }
}

fn configured(window: Window, size: (i32, i32)) {
    let display = display();
    let origin = display
        .connection
        .translate_coordinates(window.0, display.root, 0, 0);
    if let Some(origin) = origin.ok().and_then(|cookie| cookie.reply().ok()) {
        layer::follow((origin.dst_x.into(), origin.dst_y.into()));
    }
    if STATE.with(|state| state.size.replace(size)) == size {
        send(Input::Moved);
    } else {
        window.invalidate(None);
        send(Input::Resized);
    }
}

/// Reads what the window manager made of the window.
fn read_state(window: Window) {
    let display = display();
    let atoms = &display.atoms;
    let kind = AtomEnum::ATOM;
    let request =
        display
            .connection
            .get_property(false, window.0, atoms._NET_WM_STATE, kind, 0, 64);
    let Some(reply) = request.ok().and_then(|cookie| cookie.reply().ok()) else {
        return;
    };
    let states: Vec<u32> = reply.value32().into_iter().flatten().collect();
    STATE.with(|state| {
        state
            .fullscreen
            .set(states.contains(&atoms._NET_WM_STATE_FULLSCREEN));
        state.maximized.set(
            states.contains(&atoms._NET_WM_STATE_MAXIMIZED_HORZ)
                && states.contains(&atoms._NET_WM_STATE_MAXIMIZED_VERT),
        );
        state
            .hidden
            .set(states.contains(&atoms._NET_WM_STATE_HIDDEN));
    });
    window.invalidate(None);
    send(Input::Resized);
}

fn focused(window: Window, mode: NotifyMode, detail: NotifyDetail, on: bool) {
    let by_keys = [NotifyMode::GRAB, NotifyMode::UNGRAB].contains(&mode);
    let by_pointer = detail == NotifyDetail::POINTER || detail == NotifyDetail::INFERIOR;
    if by_keys || by_pointer || STATE.with(|state| state.active.replace(on)) == on {
        return;
    }
    layer::allow(on);
    send(Input::Activated(on));
    window.invalidate(None);
}

fn key(window: Window, keyboard: &mut Keyboard, event: &KeyPressEvent) {
    let pressed = keyboard.press(event.detail, event.state);
    if pressed.symbol.is_modifier_key() || field::key(window, &pressed, event.state) {
        return;
    }
    send(Input::Key(Key {
        code: key_code(&pressed),
        control: event.state.contains(KeyButMask::CONTROL),
        shift: event.state.contains(KeyButMask::SHIFT),
        alt: event.state.contains(KeyButMask::MOD1),
    }));
    for character in pressed.text.chars().filter(|c| !c.is_control()) {
        send(Input::Character(character));
    }
}

/// Whether this is the second of two quick clicks at the same place.
fn is_double(point: (f32, f32)) -> bool {
    let now = Instant::now();
    STATE.with(|state| {
        let double = state.click.take().is_some_and(|(at, place)| {
            now - at < DOUBLE_CLICK
                && (place.0 - point.0).abs() < SAME_PLACE
                && (place.1 - point.1).abs() < SAME_PLACE
        });
        if !double {
            state.click.set(Some((now, point)));
        }
        double
    })
}

fn pressed(window: Window, event: &ButtonPressEvent) {
    let point = window.scaled(event.event_x, event.event_y);
    let shift = event.state.contains(KeyButMask::SHIFT);
    let wheel = |notches: f32, horizontal: bool| {
        send(Input::Wheel {
            at: point,
            notches,
            horizontal,
        });
    };
    match event.detail {
        1 => {
            let root = (event.root_x, event.root_y);
            if let Some((direction, _)) = window.edge(point) {
                return window.start_moving(root, direction);
            }
            let double = is_double(point);
            if ask(|app| app.zone(point)) == Some(Zone::Caption) {
                if double {
                    window.toggle_maximized();
                } else {
                    STATE.with(|state| state.grip.set(Some(root)));
                }
            } else if double {
                send(Input::DoubleClick(point));
            } else {
                send(Input::PointerDown(point));
            }
        }
        4 => wheel(-1.0, shift),
        5 => wheel(1.0, shift),
        6 => wheel(-1.0, true),
        7 => wheel(1.0, true),
        _ => {}
    }
}

fn pressed_field(window: Window, field: crate::ui::Field, event: &ButtonPressEvent) {
    match event.detail {
        1 if is_double(window.scaled(event.event_x, event.event_y)) => field::select_all(field),
        1 => {
            let select = event.state.contains(KeyButMask::SHIFT);
            field::point(field, event.event_x, select);
        }
        2 => {
            field::point(field, event.event_x, false);
            clipboard::paste(window, true);
        }
        _ => {}
    }
}

fn moved(window: Window, at: (i16, i16), root: (i16, i16)) {
    const MOVE: u32 = 8;
    if let Some(start) = STATE.with(|state| state.grip.get()) {
        let far = |a: i16, b: i16| (i32::from(a) - i32::from(b)).abs() > 3;
        if far(start.0, root.0) || far(start.1, root.1) {
            STATE.with(|state| state.grip.set(None));
            window.start_moving(root, MOVE);
        }
        return;
    }
    let point = window.scaled(at.0, at.1);
    send(Input::PointerMoved(point));
    if let Some((_, name)) = window.edge(point) {
        show_cursor(name);
    } else {
        set_cursor(ask(App::cursor).unwrap_or(Cursor::Arrow));
    }
}

pub fn set_cursor(cursor: Cursor) {
    show_cursor(match cursor {
        Cursor::Arrow => "left_ptr",
        Cursor::Hand => "hand2",
        Cursor::Resize => "sb_h_double_arrow",
        Cursor::Hidden => HIDDEN,
    });
}

const HIDDEN: &str = "none";

fn show_cursor(name: &'static str) {
    if STATE.with(|state| state.cursor.replace(name)) == name {
        return;
    }
    if let Some(cursor) = cursor(name) {
        let display = display();
        let aux = ChangeWindowAttributesAux::new().cursor(cursor);
        let window = STATE.with(|state| state.window.get());
        let _ = display.connection.change_window_attributes(window, &aux);
    }
}

pub fn text_cursor() -> Option<CursorId> {
    cursor("xterm")
}

/// A cursor of the theme of the user.
fn cursor(name: &'static str) -> Option<CursorId> {
    let known = STATE.with(|state| {
        let cursors = state.cursors.borrow();
        let known = cursors.iter().find(|(known, _)| *known == name);
        known.map(|(_, cursor)| *cursor)
    });
    known.or_else(|| {
        let cursor = load_cursor(&display(), name).ok()?;
        STATE.with(|state| state.cursors.borrow_mut().push((name, cursor)));
        Some(cursor)
    })
}

fn load_cursor(display: &Rc<Display>, name: &str) -> Result<CursorId> {
    let connection = &display.connection;
    if name == HIDDEN {
        let (pixmap, cursor) = (connection.generate_id()?, connection.generate_id()?);
        connection.create_pixmap(1, pixmap, display.root, 1, 1)?;
        connection.create_cursor(cursor, pixmap, pixmap, 0, 0, 0, 0, 0, 0, 0, 0)?;
        connection.free_pixmap(pixmap)?;
        return Ok(cursor);
    }
    let screen = connection
        .setup()
        .roots
        .iter()
        .position(|screen| screen.root == display.root)
        .unwrap_or_default();
    let resources = display.resources.borrow();
    let theme = x11rb::cursor::Handle::new(connection, screen, &resources)?.reply()?;
    Ok(theme.load_cursor(connection, name)?)
}

/// Copies finished pictures into the window during a paint.
pub struct Painter {
    window: Window,
    context: Gcontext,
}

impl Painter {
    pub fn show(&self, area: Place, buffer: &Buffer) {
        let display = display();
        let depth = display.opaque.depth;
        // A connection that is gone ends the main loop.
        let _ = display.put(self.window.0, self.context, depth, area, buffer);
        if self.window.is_maximized() || self.window.is_fullscreen() {
            return;
        }
        let (width, height) = self.window.size().unwrap_or_default();
        let (width, height) = (width as u16, height as u16);
        let border = [Rectangle {
            x: 0,
            y: 0,
            width: width.saturating_sub(1),
            height: height.saturating_sub(1),
        }];
        let _ = display
            .connection
            .poly_rectangle(self.window.0, self.context, &border);
    }
}

fn paint(window: Window, context: Gcontext) {
    let Some(area) = STATE.with(|state| state.dirty.take()) else {
        return;
    };
    let painter = Painter { window, context };
    if with_app(|app| app.paint_page(&painter, area)).is_none() {
        window.invalidate(Some(area));
    }
    // Drawing may have caused events.
    drain();
}
