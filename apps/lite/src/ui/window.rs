//! What happens in the window, the same on every system, and its way to the app.

use std::cell::RefCell;
use std::collections::VecDeque;

use crate::app::App;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timer {
    Animation = 1,
    /// Frees the paint buffer once nothing moves any more.
    Rest,
    SaveSettings,
    Search,
    Tip,
    /// Hides the controls of the player.
    Idle,
    /// Counts down to the next episode and refreshes the statistics.
    Second,
    /// Looks for a new version once the start is over.
    Updates,
    /// Tells the server how far the film is.
    Report,
    /// Shows how far the episodes are that load early.
    Preload,
    /// Looks again for groups that watch together.
    Groups,
    /// The group has been waiting long enough to say so.
    Waiting,
    /// Removes a short message.
    Hint,
    /// The group may jump again.
    Jump,
    Quit,
}

#[cfg(windows)]
pub const TIMERS: [Timer; 15] = [
    Timer::Animation,
    Timer::Rest,
    Timer::SaveSettings,
    Timer::Search,
    Timer::Tip,
    Timer::Idle,
    Timer::Second,
    Timer::Updates,
    Timer::Report,
    Timer::Preload,
    Timer::Groups,
    Timer::Waiting,
    Timer::Hint,
    Timer::Jump,
    Timer::Quit,
];

/// Keys that do something. Everything that is written arrives as a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCode {
    Back,
    Down,
    End,
    Escape,
    F,
    F4,
    F5,
    F11,
    Home,
    Left,
    PageDown,
    PageUp,
    Return,
    Right,
    Space,
    Tab,
    Up,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub code: KeyCode,
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
}

/// What happens to the window. Points are device independent pixels.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Resized,
    Moved,
    /// Scale or HDR state of the monitor may be different now.
    DisplayChanged,
    Activated(bool),
    PointerMoved((f32, f32)),
    PointerLeft,
    PointerDown((f32, f32)),
    PointerUp((f32, f32)),
    DoubleClick((f32, f32)),
    RightClick((f32, f32)),
    Wheel {
        at: (f32, f32),
        notches: f32,
        horizontal: bool,
    },
    Back,
    Key(Key),
    Character(char),
    Field(Field, FieldEvent),
    Timer(Timer),
    Jobs,
    Close,
}

/// Which part of the window a point belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Content,
    Caption,
    /// Windows shows its snap layouts here.
    MaximizeButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    Hand,
    Resize,
    Hidden,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static QUEUE: RefCell<VecDeque<Input>> = const { RefCell::new(VecDeque::new()) };
}

/// Hands an event to the app. What the app does can cause
/// further events, those wait until it is done.
pub fn send(input: Input) {
    QUEUE.with_borrow_mut(|queue| queue.push_back(input));
    drain();
}

/// Handles what is waiting.
pub fn drain() {
    APP.with(|app| {
        let Ok(mut app) = app.try_borrow_mut() else {
            return;
        };
        let Some(app) = app.as_mut() else { return };
        while let Some(input) = QUEUE.with_borrow_mut(VecDeque::pop_front) {
            app.handle(input);
        }
        app.settle();
    });
}

/// Asks the app something that the system wants to know at once.
pub fn ask<T>(question: impl FnOnce(&App) -> T) -> Option<T> {
    APP.with(|app| app.try_borrow().ok()?.as_ref().map(question))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Address,
    Username,
    Password,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldEvent {
    Changed,
    Submitted,
    Left { backwards: bool },
    Cancelled,
}

/// Position and size inside the main window in physical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Puts the app into the window, which hands events to it from now on.
pub fn set_app(app: Option<App>) {
    APP.set(app);
}

/// Lets the app paint. `None` while it is busy.
pub fn with_app<T>(task: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|app| app.try_borrow_mut().ok()?.as_mut().map(task))
}
