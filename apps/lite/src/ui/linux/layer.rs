//! What lies above the page or the film.
//!
//! mpv draws into a [`Surface`], a child of the main window. X11 blends only
//! whole windows of the screen, so each [`Layer`] is one of its own that follows
//! the main window. Its content is the background, which the server repaints.

use std::cell::{Cell, RefCell};

use x11rb::connection::Connection;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ClipOrdering, ConfigureWindowAux, ConnectionExt as _,
    CreateWindowAux, EventMask, PropMode, Rectangle, StackMode, Window as WindowId, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use super::display::display;
use super::window::Window;
use crate::Result;
use crate::gfx::Buffer;
use crate::ui::Place;

/// Below this opacity a pixel is left out when nothing blends the windows.
const VISIBLE: u8 = 100;

struct Shown {
    window: WindowId,
    place: Place,
    painted: bool,
}

thread_local! {
    static LAYERS: RefCell<Vec<Shown>> = const { RefCell::new(Vec::new()) };
    /// Where the content of the main window is on the screen.
    static ORIGIN: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static ALLOWED: Cell<bool> = const { Cell::new(true) };
}

/// The main window has moved.
pub fn follow(origin: (i32, i32)) {
    if ORIGIN.replace(origin) != origin {
        LAYERS.with_borrow(|layers| layers.iter().for_each(place));
    }
}

/// Layers are above all windows, so they only stay while the app is in front.
pub fn allow(on: bool) {
    ALLOWED.set(on);
    let display = display();
    LAYERS.with_borrow(|layers| {
        for layer in layers.iter().filter(|layer| layer.painted) {
            let _ = if on {
                display.connection.map_window(layer.window)
            } else {
                display.connection.unmap_window(layer.window)
            };
        }
    });
}

fn place(layer: &Shown) {
    let (x, y) = ORIGIN.get();
    let Place {
        x: left,
        y: top,
        width,
        height,
    } = layer.place;
    let aux = ConfigureWindowAux::new()
        .x(x + left)
        .y(y + top)
        .width(width.max(1) as u32)
        .height(height.max(1) as u32);
    let _ = display().connection.configure_window(layer.window, &aux);
}

pub struct Layer {
    window: WindowId,
    place: Place,
}

impl Layer {
    pub fn create(parent: Window) -> Result<Self> {
        let display = display();
        let atoms = &display.atoms;
        let aux = CreateWindowAux::new().override_redirect(1);
        let window =
            display.create_window(display.root, display.layered, EventMask::NO_EVENT, aux)?;
        display.connection.change_property32(
            PropMode::REPLACE,
            window,
            atoms._NET_WM_WINDOW_TYPE,
            AtomEnum::ATOM,
            &[atoms._NET_WM_WINDOW_TYPE_TOOLTIP],
        )?;
        display.connection.change_property32(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_TRANSIENT_FOR,
            AtomEnum::WINDOW,
            &[parent.window()],
        )?;
        display.let_pointer_through(window)?;
        LAYERS.with_borrow_mut(|layers| {
            layers.push(Shown {
                window,
                place: Place::default(),
                painted: false,
            });
        });
        Ok(Self {
            window,
            place: Place::default(),
        })
    }

    pub fn raise(&self) {
        let aux = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
        let _ = display().connection.configure_window(self.window, &aux);
    }

    /// Returns true when the size has changed and the content is outdated.
    /// The new size is shown together with the new content.
    pub fn arrange(&mut self, wanted: Place) -> bool {
        if wanted == self.place {
            return false;
        }
        let resized = (wanted.width, wanted.height) != (self.place.width, self.place.height);
        self.place = wanted;
        if !resized {
            self.change(|layer| {
                layer.place = wanted;
                place(layer);
            });
        }
        resized
    }

    /// The server keeps a copy, the buffer can go afterwards.
    pub fn show(&self, buffer: &Buffer) -> Result<()> {
        let display = display();
        let connection = &display.connection;
        let (width, height) = (self.place.width as u16, self.place.height as u16);
        let depth = display.layered.depth;
        let pixmap = connection.generate_id()?;
        connection.create_pixmap(depth, pixmap, self.window, width, height)?;
        let context = display.create_context(pixmap)?;
        let whole = Place {
            x: 0,
            y: 0,
            ..self.place
        };
        display.put(pixmap, context, depth, whole, buffer)?;
        let aux = ChangeWindowAttributesAux::new().background_pixmap(pixmap);
        connection.change_window_attributes(self.window, &aux)?;
        self.outline(buffer)?;
        self.change(|layer| {
            layer.place = self.place;
            layer.painted = true;
            place(layer);
        });
        connection.clear_area(false, self.window, 0, 0, 0, 0)?;
        connection.free_gc(context)?;
        connection.free_pixmap(pixmap)?;
        if ALLOWED.get() {
            connection.map_window(self.window)?;
        }
        Ok(())
    }

    /// Without a compositor nothing is blended. Then the window gets the outline
    /// of what is in it.
    fn outline(&self, buffer: &Buffer) -> Result<()> {
        let display = display();
        let (set, bounding) = (shape::SO::SET, shape::SK::BOUNDING);
        if display.blends() {
            let none = x11rb::NONE;
            let connection = &display.connection;
            connection.shape_mask(set, bounding, self.window, 0, 0, none)?;
            return Ok(());
        }
        let mut parts = Vec::new();
        buffer.read(|data| outline(data, self.place.width as usize, &mut parts))?;
        let order = ClipOrdering::YX_BANDED;
        let connection = &display.connection;
        connection.shape_rectangles(set, bounding, order, self.window, 0, 0, &parts)?;
        Ok(())
    }

    fn change(&self, change: impl FnOnce(&mut Shown)) {
        LAYERS.with_borrow_mut(|layers| {
            if let Some(layer) = layers.iter_mut().find(|l| l.window == self.window) {
                change(layer);
            }
        });
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        LAYERS.with_borrow_mut(|layers| layers.retain(|layer| layer.window != self.window));
        let _ = display().connection.destroy_window(self.window);
    }
}

/// Collects the visible parts of every row.
fn outline(data: &[u8], width: usize, parts: &mut Vec<Rectangle>) {
    for (y, row) in data.as_chunks::<4>().0.chunks(width).enumerate() {
        let mut x = 0;
        while x < width {
            let visible = row[x][3] >= VISIBLE;
            let same = row[x..]
                .iter()
                .take_while(|pixel| (pixel[3] >= VISIBLE) == visible)
                .count();
            if visible {
                parts.push(Rectangle {
                    x: x as i16,
                    y: y as i16,
                    width: same as u16,
                    height: 1,
                });
            }
            x += same;
        }
    }
}

/// Where mpv puts its own window. Is destroyed after mpv has ended.
pub struct Surface {
    window: WindowId,
    /// Invisible and above mpv, so that the main window gets the pointer.
    cover: WindowId,
}

impl Surface {
    pub fn create(parent: Window) -> Result<Self> {
        let display = display();
        let connection = &display.connection;
        let aux = CreateWindowAux::new().background_pixel(0);
        let events = EventMask::NO_EVENT;
        let window = display.create_window(parent.window(), display.opaque, events, aux)?;
        let cover = connection.generate_id()?;
        connection.create_window(
            0,
            cover,
            parent.window(),
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new(),
        )?;
        // mpv has a connection of its own and must find the window.
        connection.sync()?;
        Ok(Self { window, cover })
    }

    pub fn handle(&self) -> isize {
        self.window as isize
    }

    pub fn arrange(&self, width: i32, height: i32) {
        let display = display();
        let aux = ConfigureWindowAux::new()
            .width(width.max(1) as u32)
            .height(height.max(1) as u32)
            .stack_mode(StackMode::ABOVE);
        for window in [self.window, self.cover] {
            let _ = display.connection.configure_window(window, &aux);
            let _ = display.connection.map_window(window);
        }
    }

    pub fn hide(&self) {
        for window in [self.window, self.cover] {
            let _ = display().connection.unmap_window(window);
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        for window in [self.window, self.cover] {
            let _ = display().connection.destroy_window(window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_outline_leaves_out_what_is_transparent() {
        let (on, off) = ([9, 9, 9, 255], [0, 0, 0, 0]);
        let data = [off, on, on, off, on, off, off, off];
        let mut parts = Vec::new();
        outline(data.as_flattened(), 4, &mut parts);
        let found: Vec<_> = parts.iter().map(|p| (p.x, p.y, p.width)).collect();
        assert_eq!(found, [(1, 0, 2), (0, 1, 1)]);
    }
}
