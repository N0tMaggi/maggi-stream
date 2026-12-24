use std::error::Error;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use x11rb::NONE;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
use x11rb::protocol::damage::{ConnectionExt as _, Damage, ReportLevel};
use x11rb::protocol::render::{
    Color, ConnectionExt as _, CreatePictureAux, PictOp, PictType, Pictformat, Picture,
};
use x11rb::protocol::shape::SK;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _,
    CreateWindowAux, EventMask, Rectangle, StackMode, SubwindowMode, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;

use super::{Area, Insets, place};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

const BLACK: Color = Color {
    red: 0,
    green: 0,
    blue: 0,
    alpha: 0xffff,
};

/// Draws video and page together on a thread of its own, so that neither waits for
/// the other.
pub struct Blender {
    shared: Arc<Shared>,
    windows: Windows,
    thread: Option<JoinHandle<()>>,
}

#[derive(Debug, Clone, Copy)]
struct Windows {
    main: Window,
    page: Window,
    /// mpv puts its window into this one.
    video: Window,
    /// What the user sees.
    output: Window,
}

struct Shared {
    /// The X server removes everything made here together with the connection.
    connection: RustConnection,
    wanted: Mutex<Wanted>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Wanted {
    insets: Insets,
    scale: f64,
    shown: bool,
    ended: bool,
}

impl Shared {
    fn wanted(&self) -> MutexGuard<'_, Wanted> {
        self.wanted.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Blender {
    pub fn start(main: Window, page: Window) -> Result<Self> {
        let (connection, screen) = x11rb::connect(None)?;
        connection.composite_query_version(0, 4)?.reply()?;
        connection.damage_query_version(1, 1)?.reply()?;
        connection.xfixes_query_version(5, 0)?.reply()?;
        connection.render_query_version(0, 11)?.reply()?;
        let formats = Formats::find(&connection, screen)?;
        let windows = create_windows(&connection, screen, main, page)?;

        let shared = Arc::new(Shared {
            connection,
            wanted: Mutex::new(Wanted {
                scale: 1.0,
                ..Wanted::default()
            }),
        });
        let worker = Worker::new(Arc::clone(&shared), windows, formats)?;
        let thread = thread::Builder::new()
            .name("video-blender".into())
            .stack_size(256 * 1024)
            // Fails only when the X server or the main window is gone.
            .spawn(move || drop(worker.run()))?;
        Ok(Self {
            shared,
            windows,
            thread: Some(thread),
        })
    }

    pub fn video(&self) -> Window {
        self.windows.video
    }

    pub fn show(&self) {
        self.change(|wanted| wanted.shown = true);
    }

    /// Returns the size of the video area.
    pub fn arrange(&self, insets: Insets, scale: f64) -> Option<(u32, u32)> {
        self.change(|wanted| {
            wanted.insets = insets;
            wanted.scale = scale;
        });
        let window = self.shared.connection.get_geometry(self.windows.main);
        let window = window.ok()?.reply().ok()?;
        let size = (window.width.into(), window.height.into());
        Some(place(insets, size, scale).size())
    }

    fn change(&self, change: impl FnOnce(&mut Wanted)) {
        change(&mut self.shared.wanted());
        // Without an event mask it goes to the client that made the window: the thread.
        let output = self.windows.output;
        let wake = ClientMessageEvent::new(32, output, NONE, [0; 5]);
        let connection = &self.shared.connection;
        let _ = connection.send_event(false, output, EventMask::NO_EVENT, wake);
        let _ = connection.flush();
    }
}

impl Drop for Blender {
    fn drop(&mut self) {
        self.change(|wanted| wanted.ended = true);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Formats {
    /// For windows that look like the desktop itself.
    opaque: Pictformat,
    /// 32 bits with alpha, as GTK uses it for transparent windows.
    alpha: Pictformat,
}

impl Formats {
    fn find(connection: &RustConnection, screen: usize) -> Result<Self> {
        let answer = connection.render_query_pict_formats()?.reply()?;
        let visual = connection.setup().roots[screen].root_visual;
        let opaque = answer
            .screens
            .iter()
            .flat_map(|screen| &screen.depths)
            .flat_map(|depth| &depth.visuals)
            .find(|candidate| candidate.visual == visual)
            .ok_or("the desktop has no picture format")?
            .format;
        let alpha = answer
            .formats
            .iter()
            .find(|format| {
                format.type_ == PictType::DIRECT
                    && format.depth == 32
                    && (format.direct.alpha_mask, format.direct.alpha_shift) == (0xff, 24)
                    && (format.direct.red_mask, format.direct.red_shift) == (0xff, 16)
            })
            .ok_or("the X server has no picture format with alpha")?
            .id;
        Ok(Self { opaque, alpha })
    }
}

fn create_windows(
    connection: &RustConnection,
    screen: usize,
    main: Window,
    page: Window,
) -> Result<Windows> {
    let screen = &connection.setup().roots[screen];
    let size = connection.get_geometry(main)?.reply()?;
    let create = || -> Result<Window> {
        let window = connection.generate_id()?;
        // The main window has another depth, so nothing can be copied from it.
        let looks = CreateWindowAux::new()
            .background_pixel(screen.black_pixel)
            .border_pixel(screen.black_pixel)
            .colormap(screen.default_colormap);
        connection
            .create_window(
                screen.root_depth,
                window,
                main,
                0,
                0,
                size.width,
                size.height,
                0,
                WindowClass::INPUT_OUTPUT,
                screen.root_visual,
                &looks,
            )?
            .check()?;
        Ok(window)
    };
    let windows = Windows {
        main,
        page,
        video: create()?,
        output: create()?,
    };
    let nothing = connection.generate_id()?;
    connection.xfixes_create_region(nothing, &[])?;
    connection.xfixes_set_window_shape_region(windows.output, SK::INPUT, 0, 0, nothing)?;
    connection.xfixes_destroy_region(nothing)?;

    let bottom = ConfigureWindowAux::new().stack_mode(StackMode::BELOW);
    connection.configure_window(windows.video, &bottom)?;
    connection
        .composite_redirect_window(windows.video, Redirect::MANUAL)?
        .check()?;
    connection.map_window(windows.video)?;

    let follow = ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY);
    connection
        .change_window_attributes(main, &follow)?
        .check()?;
    Ok(windows)
}

struct Worker {
    shared: Arc<Shared>,
    windows: Windows,
    formats: Formats,
    video: Picture,
    page: Picture,
    output: Picture,
    /// The next picture is put together here, so that no half finished one shows.
    canvas: Picture,
    changes: [Damage; 2],
    size: (u16, u16),
    area: Area,
    shown: bool,
}

impl Worker {
    fn new(shared: Arc<Shared>, windows: Windows, formats: Formats) -> Result<Self> {
        let connection = &shared.connection;
        let picture = |window: Window, format: Pictformat, mode: SubwindowMode| {
            let picture = connection.generate_id()?;
            let looks = CreatePictureAux::new().subwindowmode(mode);
            connection
                .render_create_picture(picture, window, format, &looks)?
                .check()?;
            Ok::<_, Box<dyn Error + Send + Sync>>(picture)
        };
        let video = picture(
            windows.video,
            formats.opaque,
            SubwindowMode::INCLUDE_INFERIORS,
        )?;
        let page = picture(
            windows.page,
            formats.alpha,
            SubwindowMode::INCLUDE_INFERIORS,
        )?;
        let output = picture(
            windows.output,
            formats.opaque,
            SubwindowMode::CLIP_BY_CHILDREN,
        )?;
        let mut changes = [NONE; 2];
        for (damage, window) in changes.iter_mut().zip([windows.video, windows.page]) {
            *damage = connection.generate_id()?;
            connection
                .damage_create(*damage, window, ReportLevel::NON_EMPTY)?
                .check()?;
        }
        Ok(Self {
            windows,
            formats,
            video,
            page,
            output,
            canvas: NONE,
            changes,
            size: (0, 0),
            area: Area::default(),
            shown: false,
            shared,
        })
    }

    fn run(mut self) -> Result<()> {
        let shared = Arc::clone(&self.shared);
        let size = shared.connection.get_geometry(self.windows.main)?.reply()?;
        self.fit((size.width, size.height))?;
        loop {
            let mut size = self.size;
            let mut next = Some(shared.connection.wait_for_event()?);
            // Everything that has piled up gives one new picture.
            while let Some(event) = next {
                match event {
                    Event::ConfigureNotify(event) if event.window == self.windows.main => {
                        size = (event.width, event.height);
                    }
                    Event::DestroyNotify(event) if event.window == self.windows.main => {
                        return Ok(());
                    }
                    _ => {}
                }
                next = shared.connection.poll_for_event()?;
            }
            let wanted = *shared.wanted();
            if wanted.ended {
                return Ok(());
            }
            self.fit(size)?;
            if wanted.shown {
                if !self.shown {
                    self.show()?;
                }
                self.draw()?;
            }
            shared.connection.flush()?;
        }
    }

    /// Hides the real page, from now on the output shows a copy of it.
    fn show(&mut self) -> Result<()> {
        let connection = &self.shared.connection;
        connection
            .composite_redirect_window(self.windows.page, Redirect::MANUAL)?
            .check()?;
        connection.map_window(self.windows.output)?;
        self.shown = true;
        Ok(())
    }

    fn fit(&mut self, size: (u16, u16)) -> Result<()> {
        let connection = &self.shared.connection;
        let Wanted { insets, scale, .. } = *self.shared.wanted();
        let area = place(insets, (size.0.into(), size.1.into()), scale);
        if area != self.area {
            self.area = area;
            // X11 has no empty windows.
            let place = ConfigureWindowAux::new()
                .x(area.left)
                .y(area.top)
                .width(area.size().0.max(1))
                .height(area.size().1.max(1));
            connection.configure_window(self.windows.video, &place)?;
        }
        if size != self.size {
            self.size = size;
            let whole = ConfigureWindowAux::new()
                .width(u32::from(size.0))
                .height(u32::from(size.1));
            connection.configure_window(self.windows.output, &whole)?;
            self.renew_canvas()?;
        }
        Ok(())
    }

    fn renew_canvas(&mut self) -> Result<()> {
        let connection = &self.shared.connection;
        if self.canvas != NONE {
            connection.render_free_picture(self.canvas)?;
        }
        let depth = connection.get_geometry(self.windows.output)?.reply()?.depth;
        let pixmap = connection.generate_id()?;
        let (width, height) = self.size;
        connection.create_pixmap(depth, pixmap, self.windows.output, width, height)?;
        self.canvas = connection.generate_id()?;
        let looks = CreatePictureAux::new();
        connection.render_create_picture(self.canvas, pixmap, self.formats.opaque, &looks)?;
        // The picture keeps it alive.
        connection.free_pixmap(pixmap)?;
        Ok(())
    }

    fn draw(&self) -> Result<()> {
        let connection = &self.shared.connection;
        // First, so that later changes are reported again.
        for damage in self.changes {
            connection.damage_subtract(damage, NONE, NONE)?;
        }
        let (width, height) = self.size;
        let area = Rectangle {
            x: self.area.left as i16,
            y: self.area.top as i16,
            width: self.area.width as u16,
            height: self.area.height as u16,
        };
        let copy = |operator, from: Picture, to: Picture, part: Rectangle| {
            connection.render_composite(
                operator,
                from,
                NONE,
                to,
                0,
                0,
                0,
                0,
                part.x,
                part.y,
                part.width,
                part.height,
            )
        };
        let whole = Rectangle {
            x: 0,
            y: 0,
            width,
            height,
        };
        if self.area.size() != (width.into(), height.into()) {
            connection.render_fill_rectangles(PictOp::SRC, self.canvas, BLACK, &[whole])?;
        }
        copy(PictOp::SRC, self.video, self.canvas, area)?;
        copy(PictOp::OVER, self.page, self.canvas, whole)?;
        copy(PictOp::SRC, self.canvas, self.output, whole)?;
        Ok(())
    }
}
