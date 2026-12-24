use std::cell::{Cell, RefCell};
use std::rc::Rc;

use zeno::{Cap, Fill, Join, Mask, Stroke, Transform};

use super::text::TextEngine;
use crate::Result;
use crate::gfx::{Align, Color, Icon, Pixels, Rect, Style};

/// Premultiplied, blue first.
type Pixel = [u8; 4];

/// An icon in one size as coverage.
struct IconMask {
    key: (Icon, u32, bool),
    left: i32,
    top: i32,
    width: i32,
    data: Vec<u8>,
}

/// Everything that outlives a single paint. Belongs to the window thread.
pub struct Gfx {
    text: RefCell<TextEngine>,
    icons: RefCell<Vec<Rc<IconMask>>>,
}

impl Gfx {
    #[expect(clippy::unnecessary_wraps, reason = "the same on every system")]
    pub fn new() -> Result<Self> {
        Ok(Self {
            text: RefCell::new(TextEngine::new()),
            icons: RefCell::default(),
        })
    }

    /// Forgets everything that can be made again.
    pub fn rest(&self) {
        self.text.borrow_mut().rest();
        self.icons.take();
    }

    /// Width and height that `text` takes when it may be at most `width` wide.
    pub fn measure(&self, text: &str, style: &Style, width: f32) -> (f32, f32) {
        let layout = self.text.borrow_mut().layout(text, style, width);
        (layout.width.ceil(), layout.height)
    }

    /// Where the caret stands in front of the character at `at`.
    pub fn caret(&self, text: &str, style: &Style, at: usize) -> f32 {
        self.text.borrow_mut().caret(text, style, at)
    }

    fn icon(&self, icon: Icon, size: u32, filled: bool) -> Rc<IconMask> {
        let key = (icon, size, filled);
        let mut icons = self.icons.borrow_mut();
        if let Some(mask) = icons.iter().find(|mask| mask.key == key) {
            return Rc::clone(mask);
        }
        let mask = Rc::new(draw_icon(key));
        icons.push(Rc::clone(&mask));
        mask
    }
}

fn draw_icon(key: (Icon, u32, bool)) -> IconMask {
    let (icon, size, filled) = key;
    // Room for the round ends of the lines.
    let side = size + 4;
    let scale = Transform::scale(size as f32 / 24.0, size as f32 / 24.0).then_translate(2.0, 2.0);
    let mut stroke = Stroke::new(2.0);
    stroke.cap(Cap::Round).join(Join::Round);
    let mut data = vec![0; (side * side) as usize];
    Mask::new(icon.path())
        .size(side, side)
        .transform(Some(scale))
        .style(stroke)
        .render_into(&mut data, None);
    if filled {
        let mut inside = vec![0; data.len()];
        Mask::new(icon.path())
            .size(side, side)
            .transform(Some(scale))
            .style(Fill::NonZero)
            .render_into(&mut inside, None);
        for (line, inside) in data.iter_mut().zip(inside) {
            *line = (*line).max(inside);
        }
    }
    IconMask {
        key,
        left: -2,
        top: -2,
        width: side as i32,
        data,
    }
}

/// Memory of a window or of the part of it that is being painted.
pub struct Buffer {
    pixels: RefCell<Vec<Pixel>>,
    width: u32,
    height: u32,
}

impl Buffer {
    #[expect(clippy::unnecessary_wraps, reason = "the same on every system")]
    pub fn new(_gfx: &Gfx, width: u32, height: u32) -> Result<Self> {
        Ok(Self {
            pixels: RefCell::new(vec![[0; 4]; width as usize * height as usize]),
            width,
            height,
        })
    }

    pub fn fits(&self, width: u32, height: u32) -> bool {
        (self.width, self.height) == (width, height)
    }

    /// Hands the finished rows to `show`, premultiplied BGRA without padding.
    #[expect(clippy::unnecessary_wraps, reason = "the same on every system")]
    pub fn read(&self, show: impl FnOnce(&[u8])) -> Result<()> {
        show(self.pixels.borrow().as_flattened());
        Ok(())
    }
}

/// A box of whole pixels inside the buffer.
#[derive(Clone, Copy)]
struct Clip {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Clip {
    fn intersect(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }
}

/// A rectangle with round corners in pixels.
struct Shape {
    center: (f32, f32),
    /// Half the size without the corners.
    core: (f32, f32),
    radius: f32,
}

impl Shape {
    fn new(rect: Rect, radius: f32) -> Self {
        let (w, h) = (rect.w / 2.0, rect.h / 2.0);
        let radius = radius.min(w).min(h).max(0.0);
        Self {
            center: (rect.x + w, rect.y + h),
            core: (w - radius, h - radius),
            radius,
        }
    }

    /// How much of the pixel around a point is inside.
    fn coverage(&self, x: f32, y: f32) -> f32 {
        let dx = (x - self.center.0).abs() - self.core.0;
        let dy = (y - self.center.1).abs() - self.core.1;
        let distance = if dx > 0.0 && dy > 0.0 {
            dx.hypot(dy)
        } else {
            dx.max(dy)
        };
        (self.radius - distance + 0.5).clamp(0.0, 1.0)
    }
}

/// One paint. Coordinates are device independent pixels of the whole pane,
/// whatever part of it `area` covers.
pub struct Canvas<'a> {
    pub gfx: &'a Gfx,
    buffer: &'a Buffer,
    area: Rect,
    scale: f32,
    /// Position of the buffer in the window, in pixels.
    origin: (f32, f32),
    clip: Cell<Clip>,
    clips: RefCell<Vec<Clip>>,
}

impl<'a> Canvas<'a> {
    #[expect(clippy::unnecessary_wraps, reason = "the same on every system")]
    pub fn begin(gfx: &'a Gfx, buffer: &'a Buffer, area: Rect, scale: f32) -> Result<Self> {
        buffer.pixels.borrow_mut().fill([0; 4]);
        Ok(Self {
            gfx,
            buffer,
            area,
            scale,
            origin: ((area.x * scale).round(), (area.y * scale).round()),
            clip: Cell::new(Clip {
                left: 0,
                top: 0,
                right: buffer.width as i32,
                bottom: buffer.height as i32,
            }),
            clips: RefCell::default(),
        })
    }

    #[expect(clippy::unnecessary_wraps, reason = "the same on every system")]
    pub fn finish(self) -> Result<()> {
        Ok(())
    }

    /// Whether anything inside `rect` can end up in this paint.
    pub fn touches(&self, rect: &Rect) -> bool {
        !self.area.intersect(rect).is_empty()
    }

    /// From device independent pixels to those of the buffer.
    fn pixels(&self, rect: Rect) -> Rect {
        Rect {
            x: rect.x * self.scale - self.origin.0,
            y: rect.y * self.scale - self.origin.1,
            w: rect.w * self.scale,
            h: rect.h * self.scale,
        }
    }

    /// Calls `draw` with every visible row of the box, its number and the
    /// column it starts with.
    fn rows(&self, area: Clip, mut draw: impl FnMut(i32, i32, &mut [Pixel])) {
        let area = area.intersect(self.clip.get());
        if area.left >= area.right {
            return;
        }
        let mut pixels = self.buffer.pixels.borrow_mut();
        let width = self.buffer.width as usize;
        for y in area.top..area.bottom {
            let start = y as usize * width;
            let row = &mut pixels[start + area.left as usize..start + area.right as usize];
            draw(y, area.left, row);
        }
    }

    /// Fills by coverage. Between the corners every pixel of a row is the same.
    fn shade(&self, rect: Rect, corner: f32, color: Color, coverage: impl Fn(f32, f32) -> f32) {
        let source = premultiplied(color);
        let flat = (
            (rect.x + corner).ceil() as i32 + 1,
            (rect.right() - corner).floor() as i32 - 1,
        );
        let middle = rect.x + rect.w / 2.0;
        self.rows(outwards(rect), |y, left, row| {
            let y = y as f32 + 0.5;
            let right = left + row.len() as i32;
            let from = flat.0.clamp(left, right);
            let to = flat.1.clamp(from, right);
            for x in (left..from).chain(to..right) {
                let amount = coverage(x as f32 + 0.5, y);
                blend(&mut row[(x - left) as usize], source, byte(amount));
            }
            let amount = byte(coverage(middle, y));
            let row = &mut row[(from - left) as usize..(to - left) as usize];
            if amount == 255 && source[3] == 255 {
                row.fill(source);
            } else if amount > 0 {
                for pixel in row {
                    blend(pixel, source, amount);
                }
            }
        });
    }

    pub fn fill(&self, rect: Rect, color: Color) {
        self.fill_round(rect, 0.0, color);
    }

    pub fn fill_round(&self, rect: Rect, radius: f32, color: Color) {
        if self.touches(&rect) {
            let (rect, radius) = (self.pixels(rect), radius * self.scale);
            let shape = Shape::new(rect, radius);
            self.shade(rect, radius, color, |x, y| shape.coverage(x, y));
        }
    }

    /// The line lies completely inside of `rect`.
    pub fn stroke_round(&self, rect: Rect, radius: f32, width: f32, color: Color) {
        if self.touches(&rect) {
            let (rect, radius) = (self.pixels(rect), radius * self.scale);
            let width = width * self.scale;
            let outer = Shape::new(rect, radius);
            let inner = Shape::new(rect.inset(width, width), radius - width);
            self.shade(rect, radius.max(width), color, |x, y| {
                (outer.coverage(x, y) - inner.coverage(x, y)).max(0.0)
            });
        }
    }

    pub fn fill_circle(&self, (x, y): (f32, f32), radius: f32, color: Color) {
        let rect = Rect::new(x - radius, y - radius, 2.0 * radius, 2.0 * radius);
        self.fill_round(rect, radius, color);
    }

    /// Draws at the top left of `rect` and returns the height it took.
    pub fn text(&self, text: &str, rect: Rect, style: Style) -> f32 {
        if style.lines == 1 {
            let line = style.line_height();
            if !self.touches(&Rect { h: line, ..rect }) {
                return line;
            }
        }
        let mut engine = self.gfx.text.borrow_mut();
        let layout = engine.layout(text, &style, rect.w);
        if !self.touches(&Rect {
            h: layout.height,
            ..rect
        }) {
            return layout.height;
        }
        let color = premultiplied(style.color);
        let place = self.pixels(rect);
        for line in &layout.lines {
            let free = (rect.w - line.width).max(0.0);
            let shift = match style.align {
                Align::Left => 0.0,
                Align::Center => free / 2.0,
                Align::Right => free,
            };
            let start = (
                place.x + shift * self.scale,
                (place.y + line.baseline * self.scale).round(),
            );
            for glyph in &line.glyphs {
                let glyph = glyph.physical(start, self.scale);
                if let Some(image) = engine.glyph(glyph.cache_key) {
                    let at = (glyph.x + image.left, glyph.y - image.top);
                    if image.colored {
                        self.copy(&image.data, image.width, at);
                    } else {
                        self.stamp(&image.data, image.width, at, color);
                    }
                }
            }
        }
        layout.height
    }

    /// One line, vertically centred.
    pub fn label(&self, text: &str, rect: Rect, style: Style) {
        let height = style.line_height();
        let line = Rect {
            y: rect.y + ((rect.h - height) / 2.0).round(),
            h: height,
            ..rect
        };
        self.text(text, line, style.lines(1));
    }

    pub fn icon(&self, icon: Icon, rect: Rect, color: Color, filled: bool) {
        if !self.touches(&rect) {
            return;
        }
        let place = self.pixels(rect);
        let mask = self.gfx.icon(icon, place.w.round() as u32, filled);
        let at = (
            place.x.round() as i32 + mask.left,
            place.y.round() as i32 + mask.top,
        );
        self.stamp(&mask.data, mask.width, at, premultiplied(color));
    }

    /// Paints with a colour through a mask.
    fn stamp(&self, mask: &[u8], width: i32, at: (i32, i32), color: Pixel) {
        self.rows(area_of(mask.len(), width, at), |y, left, row| {
            let start = ((y - at.1) * width + left - at.0) as usize;
            for (pixel, amount) in row.iter_mut().zip(&mask[start..]) {
                blend(pixel, color, *amount);
            }
        });
    }

    fn copy(&self, data: &[u8], width: i32, at: (i32, i32)) {
        let data = data.as_chunks::<4>().0;
        self.rows(area_of(data.len(), width, at), |y, left, row| {
            let start = ((y - at.1) * width + left - at.0) as usize;
            for (pixel, source) in row.iter_mut().zip(&data[start..]) {
                blend(pixel, *source, 255);
            }
        });
    }

    #[expect(clippy::unnecessary_wraps, reason = "the same on every system")]
    pub fn image(&self, pixels: &Pixels, rect: Rect, radius: f32) -> Result<()> {
        if !self.touches(&rect) || pixels.width == 0 || pixels.height == 0 {
            return Ok(());
        }
        // On whole pixels, so that a picture of the right size stays sharp.
        let place = self.pixels(rect);
        let place = Rect::new(
            place.x.round(),
            place.y.round(),
            place.w.round(),
            place.h.round(),
        );
        let radius = radius * self.scale;
        let shape = Shape::new(place, radius);
        let data = pixels.data.as_chunks::<4>().0;
        let source = |position: f32, start: f32, size: f32, count: u32| {
            let count = count as f32;
            // Rounding may make a difference of one pixel.
            let factor = if (count - size).abs() <= 1.5 {
                1.0
            } else {
                count / size
            };
            ((position - start) * factor).clamp(0.0, count - 1.0) as usize
        };
        let area = outwards(place);
        let columns: Vec<usize> = (area.left..area.right)
            .map(|x| source(x as f32 + 0.5, place.x, place.w, pixels.width))
            .collect();
        self.rows(area, |y, left, row| {
            let y = y as f32 + 0.5;
            let line = source(y, place.y, place.h, pixels.height) * pixels.width as usize;
            let round = y - place.y < radius || place.bottom() - y < radius;
            let line = &data[line..line + pixels.width as usize];
            let columns = &columns[(left - area.left) as usize..];
            for ((x, column), pixel) in (left..).zip(columns).zip(row) {
                let amount = if round {
                    byte(shape.coverage(x as f32 + 0.5, y))
                } else {
                    255
                };
                blend(pixel, line[*column], amount);
            }
        });
        Ok(())
    }

    pub fn push_clip(&self, rect: Rect) {
        let before = self.clip.get();
        self.clips.borrow_mut().push(before);
        let rect = self.pixels(rect);
        self.clip.set(before.intersect(Clip {
            left: rect.x.round() as i32,
            top: rect.y.round() as i32,
            right: rect.right().round() as i32,
            bottom: rect.bottom().round() as i32,
        }));
    }

    pub fn pop_clip(&self) {
        if let Some(before) = self.clips.borrow_mut().pop() {
            self.clip.set(before);
        }
    }
}

fn outwards(rect: Rect) -> Clip {
    Clip {
        left: rect.x.floor() as i32,
        top: rect.y.floor() as i32,
        right: rect.right().ceil() as i32,
        bottom: rect.bottom().ceil() as i32,
    }
}

fn area_of(length: usize, width: i32, (left, top): (i32, i32)) -> Clip {
    Clip {
        left,
        top,
        right: left + width,
        bottom: top + length as i32 / width.max(1),
    }
}

fn byte(amount: f32) -> u8 {
    (amount * 255.0 + 0.5) as u8
}

fn premultiplied(color: Color) -> Pixel {
    let channel = |shift: u32| byte((color.rgb >> shift & 0xff) as f32 / 255.0 * color.alpha);
    [channel(0), channel(8), channel(16), byte(color.alpha)]
}

/// `a * b / 255`, rounded.
fn times(a: u8, b: u8) -> u8 {
    let product = u32::from(a) * u32::from(b) + 128;
    ((product + (product >> 8)) >> 8) as u8
}

/// Puts a premultiplied colour over a pixel.
fn blend(below: &mut Pixel, above: Pixel, amount: u8) {
    if amount == 0 {
        return;
    }
    if amount == 255 && above[3] == 255 {
        *below = above;
        return;
    }
    let above = above.map(|channel| times(channel, amount));
    let through = 255 - above[3];
    for (below, above) in below.iter_mut().zip(above) {
        *below = above.saturating_add(times(*below, through));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Weight;

    const WHITE: Color = Color::rgb(0xff_ffff);

    fn draw(scale: f32, view: impl FnOnce(&Canvas<'_>)) -> Vec<Pixel> {
        let gfx = Gfx::new().unwrap();
        let buffer = Buffer::new(&gfx, 40, 20).unwrap();
        let area = Rect::new(0.0, 0.0, 40.0 / scale, 20.0 / scale);
        view(&Canvas::begin(&gfx, &buffer, area, scale).unwrap());
        buffer.pixels.take()
    }

    #[test]
    fn rectangles_have_sharp_edges() {
        let pixels = draw(2.0, |canvas| {
            canvas.fill(Rect::new(1.0, 1.0, 5.0, 5.0), WHITE);
        });
        assert_eq!(pixels[2 * 40 + 1], [0; 4]);
        assert_eq!(pixels[2 * 40 + 2], [255; 4]);
        assert_eq!(pixels[11 * 40 + 11], [255; 4]);
        assert_eq!(pixels[11 * 40 + 12], [0; 4]);
        assert_eq!(pixels[12 * 40 + 11], [0; 4]);
    }

    #[test]
    fn round_corners_stay_empty() {
        let pixels = draw(1.0, |canvas| {
            canvas.fill_round(Rect::new(0.0, 0.0, 20.0, 20.0), 10.0, WHITE);
        });
        assert_eq!(pixels[0], [0; 4]);
        assert_eq!(pixels[10 * 40 + 10], [255; 4]);
    }

    #[test]
    fn pictures_fill_their_place() {
        let picture = Pixels {
            width: 2,
            height: 1,
            data: [[1, 2, 3, 255], [4, 5, 6, 255]].as_flattened().into(),
        };
        let pixels = draw(1.0, |canvas| {
            canvas.push_clip(Rect::new(3.0, 0.0, 40.0, 20.0));
            let place = Rect::new(2.0, 1.0, 8.0, 4.0);
            canvas.image(&picture, place, 0.0).unwrap();
        });
        assert_eq!(pixels[40 + 2], [0; 4]);
        assert_eq!(pixels[40 + 3], [1, 2, 3, 255]);
        assert_eq!(pixels[40 + 5], [1, 2, 3, 255]);
        assert_eq!(pixels[4 * 40 + 6], [4, 5, 6, 255]);
        assert_eq!(pixels[4 * 40 + 9], [4, 5, 6, 255]);
        assert_eq!(pixels[4 * 40 + 10], [0; 4]);
    }

    #[test]
    fn a_clip_ends_with_its_partner() {
        let pixels = draw(1.0, |canvas| {
            canvas.push_clip(Rect::new(0.0, 0.0, 10.0, 10.0));
            canvas.push_clip(Rect::new(5.0, 0.0, 10.0, 10.0));
            canvas.fill(Rect::new(0.0, 0.0, 40.0, 5.0), WHITE);
            canvas.pop_clip();
            canvas.pop_clip();
            canvas.fill(Rect::new(30.0, 0.0, 10.0, 5.0), WHITE);
        });
        assert_eq!(pixels[4], [0; 4]);
        assert_eq!(pixels[5], [255; 4]);
        assert_eq!(pixels[10], [0; 4]);
        assert_eq!(pixels[30], [255; 4]);
    }

    #[test]
    fn half_transparent_colours_mix() {
        let pixels = draw(1.0, |canvas| {
            canvas.fill(canvas.area, Color::rgb(0));
            canvas.fill(canvas.area, WHITE.with_alpha(0.5));
        });
        assert_eq!(pixels[0], [128, 128, 128, 255]);
    }

    #[test]
    fn long_text_ends_in_an_ellipsis() {
        let gfx = Gfx::new().unwrap();
        let style = Style::new(14.0, WHITE).weight(Weight::Semibold);
        let text = "A title that is far too long for its place";
        let (full, height) = gfx.measure(text, &style, 1000.0);
        assert!(full > 200.0 && height == style.line_height());
        let (short, _) = gfx.measure(text, &style, 100.0);
        assert!(short > 60.0 && short <= 100.0);
        let (_, two) = gfx.measure(text, &style.lines(2), 100.0);
        assert_eq!(two, 2.0 * style.line_height());
        let (_, all) = gfx.measure(text, &style.lines(0), 100.0);
        assert!(all > two);
    }
}
