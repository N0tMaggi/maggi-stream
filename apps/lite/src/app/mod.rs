//! The state of the app and the panes that show it.
//!
//! While browsing, everything is painted into the main window. While a film
//! plays, mpv covers the window and each group of controls is a layer above it.
//! Menus are layers in both cases.

mod action;
pub mod browse;
mod input;
mod update;
mod updates;
mod welcome;

use std::borrow::Cow;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use maggi_mpv::display::{self, NvidiaAdapter};
use maggi_updates::{Edition, Updates};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{DIB_RGB_COLORS, HDC, SetDIBitsToDevice};
use windows::Win32::System::Memory::{GetProcessHeap, HEAP_FLAGS, HeapCompact};
use windows::core::Result;

pub use action::{Action, PlayerAction, Slider};
pub use browse::Browse;
pub use updates::{Check, Step, Update};
pub use welcome::Welcome;

use crate::gfx::{Buffer, Canvas, Gfx, Rect, decode_cover};
use crate::images::Images;
use crate::jobs::{Job, Remote};
use crate::menu::OpenMenu;
use crate::pages;
use crate::player::PlayerScreen;
use crate::session::Session;
use crate::settings::{self, Settings, Store};
use crate::text::{Language, Text};
use crate::ui::{
    Drag, Field, Fields, Frame, Layer, Output, Place, ScrollId, Scrolls, Surface, Timer, Window,
    theme,
};

const LOGO: &[u8] = include_bytes!("../../assets/logo.png");

/// A buffer that is not used for this long is given back.
const REST_AFTER: u32 = 1500;
/// The start has better things to do than asking for a new version.
const UPDATES_AFTER: u32 = 5000;

/// Parts of the window in drawing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PaneId {
    Page,
    Divider,
    Stats,
    Top,
    Bar,
    Center,
    Panel,
    Menu(usize),
    Tip,
}

struct Pane {
    id: PaneId,
    rect: Rect,
    layer: Layer,
    output: Output,
    outdated: bool,
}

/// Keyboard focus or pointer target: a pane and the number of a hit in it.
type Spot = (PaneId, usize);

pub struct App {
    pub window: Window,
    pub remote: Remote,
    jobs: Receiver<Job>,
    gfx: Rc<Gfx>,
    pub text: &'static Text,
    pub store: Store,
    pub session: Session,
    pub images: Images,
    pub scrolls: Scrolls,
    pub fields: Fields,

    pub welcome: Welcome,
    pub server_name: String,
    /// One line above the page, until it is closed.
    pub notice: Option<&'static str>,
    updates: Arc<Updates>,
    pub update: Update,
    /// Goes into the address field as soon as it exists.
    pending_address: Option<String>,
    pub browse: Option<Browse>,
    pub player: Option<PlayerScreen>,
    /// How many players have been opened, the last number is the current one.
    pub players: u64,
    /// Surfaces of closed players, until their mpv has ended.
    pub closing: Vec<(u64, Option<Surface>)>,
    /// The card mpv should use and whether the monitor runs in HDR.
    pub adapter: Option<NvidiaAdapter>,
    pub hdr: bool,
    /// Reports to the server that are still on their way after closing.
    pub reporters: u32,
    pub menus: Vec<OpenMenu>,
    /// Picture setting whose explanation is unfolded.
    pub explained: Option<&'static str>,
    pub active: bool,

    /// Size of the window in device independent pixels.
    pub size: (f32, f32),
    pub scale: f32,
    page: Output,
    buffer: Option<Buffer>,
    panes: Vec<Pane>,
    pointer: Option<(f32, f32)>,
    hover: Option<Spot>,
    pressed: Option<Spot>,
    /// The button went down on the picture itself.
    video_pressed: bool,
    drag: Option<Drag>,
    focus: Option<Spot>,
    tip: Option<(Cow<'static, str>, Rect)>,
    quitting: bool,
}

impl App {
    pub fn new(window: Window) -> Result<Self> {
        let (sender, jobs) = mpsc::channel();
        let store = Store::open(settings::folder());
        let language = store.settings.language.unwrap_or_else(Language::of_windows);
        let scale = window.scale();
        let updates = Updates::load(store.folder().join("updates.json"), Edition::Lite);
        let mut app = Self {
            window,
            remote: Remote::new(sender, window.handle().0 as isize),
            jobs,
            gfx: Rc::new(Gfx::new()?),
            text: language.text(),
            store,
            session: Session::load(),
            images: Images::default(),
            scrolls: Scrolls::default(),
            fields: Fields::new(window.handle(), scale),
            welcome: Welcome::default(),
            server_name: String::new(),
            notice: None,
            updates: Arc::new(updates),
            update: Update::default(),
            pending_address: None,
            browse: None,
            player: None,
            players: 0,
            closing: Vec::new(),
            adapter: display::nvidia_adapter(),
            hdr: display::hdr_active(window.handle().0 as isize),
            reporters: 0,
            menus: Vec::new(),
            explained: None,
            active: true,
            size: (0.0, 0.0),
            scale,
            page: Output::default(),
            buffer: None,
            panes: Vec::new(),
            pointer: None,
            hover: None,
            pressed: None,
            video_pressed: false,
            drag: None,
            focus: None,
            tip: None,
            quitting: false,
        };
        app.window.set_timer(Timer::Updates, UPDATES_AFTER);
        if app.session.user().is_some() {
            app.open_browse();
        }
        Ok(app)
    }

    pub fn settings(&self) -> &Settings {
        &self.store.settings
    }

    /// Changes settings and writes them a moment later.
    pub fn change_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.store.settings);
        self.window.set_timer(Timer::SaveSettings, 800);
        self.redraw();
    }

    // --- Panes ---

    /// Everything has to be painted again.
    pub fn redraw(&mut self) {
        self.redraw_page(None);
        for pane in &mut self.panes {
            pane.outdated = true;
        }
    }

    pub fn redraw_pane(&mut self, id: PaneId) {
        if id == PaneId::Page {
            self.redraw_page(None);
        } else if let Some(pane) = self.panes.iter_mut().find(|pane| pane.id == id) {
            pane.outdated = true;
        }
    }

    fn redraw_page(&self, area: Option<Rect>) {
        self.window.invalidate(area.map(|area| {
            let area = area.inset(-4.0, -4.0);
            let place = self.place(area);
            RECT {
                left: place.x,
                top: place.y,
                right: place.x + place.width,
                bottom: place.y + place.height,
            }
        }));
    }

    /// From device independent to physical pixels, rounded outwards.
    fn place(&self, rect: Rect) -> Place {
        let (x, y) = (
            (rect.x * self.scale).floor() as i32,
            (rect.y * self.scale).floor() as i32,
        );
        Place {
            x,
            y,
            width: (rect.right() * self.scale).ceil() as i32 - x,
            height: (rect.bottom() * self.scale).ceil() as i32 - y,
        }
    }

    pub fn full(&self) -> Rect {
        Rect::new(0.0, 0.0, self.size.0, self.size.1)
    }

    /// The panes that should exist now, from bottom to top.
    fn wanted_panes(&self) -> Vec<(PaneId, Rect)> {
        let mut wanted = Vec::new();
        if let Some(player) = &self.player {
            player.panes(self, &mut wanted);
        }
        for level in 0..self.menus.len() {
            wanted.push((PaneId::Menu(level), self.menu_rect(level)));
        }
        if let Some((text, anchor)) = &self.tip {
            wanted.push((PaneId::Tip, pages::tip_rect(self, text, *anchor)));
        }
        wanted
    }

    /// Brings the panes in line with the state after events were handled.
    pub fn settle(&mut self) {
        let wanted = self.wanted_panes();
        self.panes
            .retain(|pane| wanted.iter().any(|(id, _)| *id == pane.id));
        let mut added = false;
        for (id, rect) in wanted {
            let place = self.place(rect);
            let index = self.panes.iter().position(|pane| pane.id == id);
            let index = index.or_else(|| {
                let layer = Layer::create(self.window.handle()).ok()?;
                self.panes.push(Pane {
                    id,
                    rect,
                    layer,
                    output: Output::default(),
                    outdated: true,
                });
                added = true;
                Some(self.panes.len() - 1)
            });
            if let Some(pane) = index.map(|index| &mut self.panes[index]) {
                pane.rect = rect;
                pane.outdated |= pane.layer.arrange(place);
            }
        }
        if added {
            self.panes.sort_by_key(|pane| pane.id);
            for pane in &self.panes {
                pane.layer.raise();
            }
        }
        for index in 0..self.panes.len() {
            // Twice at most: once more when a scroll position was corrected.
            for _ in 0..2 {
                if std::mem::take(&mut self.panes[index].outdated) {
                    self.paint_pane(index);
                }
            }
        }
        if self.scrolls.moving() {
            self.window.set_timer(Timer::Animation, 10);
        }
    }

    fn paint_pane(&mut self, index: usize) {
        let (id, rect) = (self.panes[index].id, self.panes[index].rect);
        let place = self.place(rect);
        if place.width <= 0 || place.height <= 0 {
            return;
        }
        let gfx = Rc::clone(&self.gfx);
        let Ok(buffer) = Buffer::new(&gfx, place.width as u32, place.height as u32) else {
            return;
        };
        let origin = Rect {
            x: place.x as f32 / self.scale,
            y: place.y as f32 / self.scale,
            ..rect
        };
        let area = Rect {
            w: place.width as f32 / self.scale,
            h: place.height as f32 / self.scale,
            ..origin
        };
        if let Some(output) = self.draw(&gfx, &buffer, area, id, |app, frame| {
            pages::draw(app, frame, id, rect);
        }) {
            let pane = &mut self.panes[index];
            pane.outdated |= output.repaint;
            pane.output = output;
            // Tried again with the next change.
            let _ = pane.layer.show(&buffer);
        }
    }

    /// Paints the main window. Returns false if that was not possible now.
    pub fn paint_page(&mut self, context: HDC, area: RECT) -> bool {
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        if width <= 0 || height <= 0 || self.player.is_some() {
            return true;
        }
        let gfx = Rc::clone(&self.gfx);
        let size = (width as u32, height as u32);
        let buffer = self.buffer.take().filter(|b| b.fits(size.0, size.1));
        let Some(buffer) = buffer.or_else(|| Buffer::new(&gfx, size.0, size.1).ok()) else {
            return true;
        };
        let dirty = Rect::new(
            area.left as f32 / self.scale,
            area.top as f32 / self.scale,
            width as f32 / self.scale,
            height as f32 / self.scale,
        );
        let output = self.draw(&gfx, &buffer, dirty, PaneId::Page, |app, frame| {
            frame.canvas.fill(app.full(), theme::BG);
            pages::draw(app, frame, PaneId::Page, app.full());
        });
        if let Some(output) = output {
            let info = crate::ui::bitmap_info(width, height);
            // Without memory the old content stays.
            let _ = buffer.read(|rows| {
                // SAFETY: `rows` are as many as `info` announces.
                unsafe {
                    SetDIBitsToDevice(
                        context,
                        area.left,
                        area.top,
                        size.0,
                        size.1,
                        0,
                        0,
                        0,
                        size.1,
                        rows.as_ptr().cast(),
                        &info,
                        DIB_RGB_COLORS,
                    )
                };
            });
            self.fields.arrange(&output.fields);
            if let Some(address) = self.pending_address.take() {
                self.fields.set_text(Field::Address, &address);
            }
            if output.repaint {
                self.redraw_page(None);
            }
            self.page = output;
            self.load_chunks();
        }
        self.buffer = Some(buffer);
        self.window.set_timer(Timer::Rest, REST_AFTER);
        true
    }

    fn draw(
        &mut self,
        gfx: &Gfx,
        buffer: &Buffer,
        area: Rect,
        id: PaneId,
        view: impl FnOnce(&Self, &mut Frame<'_>),
    ) -> Option<Output> {
        let canvas = Canvas::begin(gfx, buffer, area, self.scale).ok()?;
        // A menu above the page must not cancel the posters below.
        let with_images = matches!(id, PaneId::Page | PaneId::Center);
        // Taken out so that the view can read the app and still use both.
        let mut images = std::mem::take(&mut self.images);
        let mut scrolls = std::mem::take(&mut self.scrolls);
        if with_images {
            images.begin_paint();
        }
        let mut frame = Frame::new(canvas, self.text, &mut images, &mut scrolls, self.scale);
        frame.pointer = self.pointer.filter(|_| self.drag.is_none());
        frame.focus = self.focus_in(id);
        view(self, &mut frame);
        let output = frame.finish();
        if with_images {
            images.end_paint();
        }
        self.images = images;
        self.scrolls = scrolls;
        Some(output)
    }

    pub fn tip_text(&self) -> Option<&str> {
        self.tip.as_ref().map(|(text, _)| text.as_ref())
    }

    pub fn draw_logo(&self, frame: &Frame<'_>, rect: Rect) {
        let size = (rect.w * self.scale).round() as u32;
        // Decoded on the fly: it is small, and rarely painted.
        if frame.canvas.touches(&rect)
            && let Ok(logo) = decode_cover(LOGO, size, size)
        {
            // Without memory the logo is the least of the problems.
            let _ = frame.canvas.image(&logo, rect, 0.0);
        }
    }

    pub fn measure(&self, text: &str, style: &crate::gfx::Style, width: f32) -> (f32, f32) {
        self.gfx.measure(text, style, width)
    }

    /// Whether `spot` has the keyboard focus, for the pane being drawn.
    fn focus_in(&self, pane: PaneId) -> Option<usize> {
        self.focus.filter(|(id, _)| *id == pane).map(|(_, hit)| hit)
    }

    fn output(&self, id: PaneId) -> Option<&Output> {
        if id == PaneId::Page {
            return Some(&self.page);
        }
        self.panes
            .iter()
            .find(|pane| pane.id == id)
            .map(|pane| &pane.output)
    }

    /// Nothing has been painted for a while: gives memory back to Windows.
    pub fn rest(&mut self) {
        self.buffer = None;
        // SAFETY: the heap of the process always exists.
        unsafe {
            if let Ok(heap) = GetProcessHeap() {
                HeapCompact(heap, HEAP_FLAGS(0));
            }
        }
    }

    /// Gives back what only painting the page needs.
    pub fn release_page_memory(&mut self) {
        self.buffer = None;
        self.page = Output::default();
        self.scrolls.forget(ScrollId::Sidebar);
        self.fields.arrange(&[]);
        self.window.set_timer(Timer::Rest, REST_AFTER);
    }
}
