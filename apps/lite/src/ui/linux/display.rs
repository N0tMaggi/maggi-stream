//! The connection to the X server and what is known about it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    ColormapAlloc, ConnectionExt as _, CreateGCAux, CreateWindowAux, Drawable, EventMask, Gcontext,
    ImageFormat, ImageOrder, Screen, VisualClass, Window as WindowId, WindowClass,
};
use x11rb::resource_manager::{self, Database};
use x11rb::rust_connection::RustConnection;

use crate::Result;
use crate::gfx::Buffer;
use crate::ui::{Place, theme};

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        CLIPBOARD,
        PASTE: b"MAGGI_PASTE",
        TARGETS,
        TEXT_PLAIN: b"text/plain;charset=utf-8",
        UTF8_STRING,
        WM_CHANGE_STATE,
        WM_DELETE_WINDOW,
        WM_PROTOCOLS,
        _MOTIF_WM_HINTS,
        _NET_WM_BYPASS_COMPOSITOR,
        _NET_WM_ICON,
        _NET_WM_MOVERESIZE,
        _NET_WM_NAME,
        _NET_WM_PID,
        _NET_WM_PING,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_TOOLTIP,
    }
}

/// How the pixels of a kind of window look to the server.
#[derive(Clone, Copy)]
pub struct Format {
    pub depth: u8,
    visual: u32,
    colormap: u32,
}

pub struct Display {
    pub connection: RustConnection,
    pub root: WindowId,
    pub atoms: Atoms,
    pub opaque: Format,
    /// With transparency.
    pub layered: Format,
    pub scale: Cell<f32>,
    pub resources: RefCell<Database>,
    /// Belongs to the program that blends transparent windows, if there is one.
    compositor: u32,
}

thread_local! {
    static DISPLAY: RefCell<Option<Rc<Display>>> = const { RefCell::new(None) };
}

/// The display of the window thread.
#[expect(clippy::expect_used, reason = "nothing here runs before `open`")]
pub fn display() -> Rc<Display> {
    DISPLAY
        .with_borrow(Option::clone)
        .expect("the window thread has opened its display")
}

pub fn open() -> Result<Rc<Display>> {
    let (connection, number) =
        x11rb::connect(None).map_err(|error| format!("There is no X11 display: {error}"))?;
    if connection.setup().image_byte_order != ImageOrder::LSB_FIRST {
        return Err("The X11 display uses an unknown byte order".into());
    }
    let screen = &connection.setup().roots[number];
    let root = screen.root;
    let opaque = format(&connection, screen, 24)?;
    let layered = format(&connection, screen, 32)?;
    let atoms = Atoms::new(&connection)?.reply()?;
    let name = format!("_NET_WM_CM_S{number}");
    let compositor = connection.intern_atom(false, name.as_bytes())?;
    let compositor = compositor.reply()?.atom;
    let resources = resource_manager::new_from_default(&connection)?;
    connection.extension_information(shape::X11_EXTENSION_NAME)?;
    let display = Rc::new(Display {
        root,
        atoms,
        opaque,
        layered,
        scale: Cell::new(scale(&resources)),
        resources: RefCell::new(resources),
        compositor,
        connection,
    });
    DISPLAY.set(Some(Rc::clone(&display)));
    Ok(display)
}

/// Finds windows with 8 bits per colour, blue in the lowest byte.
fn format(connection: &RustConnection, screen: &Screen, depth: u8) -> Result<Format> {
    let visual = screen
        .allowed_depths
        .iter()
        .filter(|allowed| allowed.depth == depth)
        .flat_map(|allowed| &allowed.visuals)
        .find(|visual| {
            visual.class == VisualClass::TRUE_COLOR
                && (visual.red_mask, visual.blue_mask) == (0xff_0000, 0xff)
        })
        .ok_or("The X11 display has no window with enough colours")?
        .visual_id;
    let colormap = connection.generate_id()?;
    connection.create_colormap(ColormapAlloc::NONE, colormap, screen.root, visual)?;
    Ok(Format {
        depth,
        visual,
        colormap,
    })
}

fn scale(resources: &Database) -> f32 {
    let density = resources.get_value::<f32>("Xft.dpi", "").ok().flatten();
    (density.unwrap_or(96.0) / 96.0).clamp(1.0, 4.0)
}

impl Display {
    /// The user may have changed the scale. Returns true if so.
    pub fn read_scale(&self) -> bool {
        let Ok(resources) = resource_manager::new_from_default(&self.connection) else {
            return false;
        };
        let scale = scale(&resources);
        self.resources.replace(resources);
        self.scale.replace(scale) != scale
    }

    /// Whether transparent windows are blended with what is below them.
    pub fn blends(&self) -> bool {
        let owner = self.connection.get_selection_owner(self.compositor);
        owner
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|reply| reply.owner != x11rb::NONE)
    }

    pub fn create_window(
        &self,
        parent: WindowId,
        format: Format,
        events: EventMask,
        aux: CreateWindowAux,
    ) -> Result<WindowId> {
        let window = self.connection.generate_id()?;
        let aux = aux
            .border_pixel(0)
            .colormap(format.colormap)
            .event_mask(events);
        self.connection.create_window(
            format.depth,
            window,
            parent,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            format.visual,
            &aux,
        )?;
        Ok(window)
    }

    /// Drawing into child windows is left out.
    pub fn create_context(&self, target: Drawable) -> Result<Gcontext> {
        let context = self.connection.generate_id()?;
        let aux = CreateGCAux::new()
            .foreground(theme::LINE.pixel())
            .graphics_exposures(0);
        self.connection.create_gc(context, target, &aux)?;
        Ok(context)
    }

    /// Copies a finished picture, in parts if it is large.
    pub fn put(
        &self,
        target: Drawable,
        context: Gcontext,
        depth: u8,
        place: Place,
        buffer: &Buffer,
    ) -> Result<()> {
        let stride = place.width as usize * 4;
        // The request itself needs a few bytes as well.
        let most = self.connection.maximum_request_bytes().min(1 << 20) - 64;
        let rows = (most / stride).max(1);
        let mut result = Ok(());
        buffer.read(|data| {
            for (index, part) in data.chunks(rows * stride).enumerate() {
                let sent = self.connection.put_image(
                    ImageFormat::Z_PIXMAP,
                    target,
                    context,
                    place.width as u16,
                    (part.len() / stride) as u16,
                    place.x as i16,
                    (place.y as usize + index * rows) as i16,
                    0,
                    depth,
                    part,
                );
                if let Err(error) = sent {
                    result = Err(error.into());
                    return;
                }
            }
        })?;
        result
    }

    /// Lets the pointer reach what is below the window.
    pub fn let_pointer_through(&self, window: WindowId) -> Result<()> {
        self.connection.shape_rectangles(
            shape::SO::SET,
            shape::SK::INPUT,
            x11rb::protocol::xproto::ClipOrdering::UNSORTED,
            window,
            0,
            0,
            &[],
        )?;
        Ok(())
    }
}
