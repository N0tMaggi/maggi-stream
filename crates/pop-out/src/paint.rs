//! Draws the controls into a picture with transparency. They are few and simple, so this
//! needs no graphics library.

use crate::View;
use crate::layout::{MARGIN, Part, Rect};

/// Lies over the film while the controls are visible.
const SHADE: f32 = 0.45;
const WHITE: [f32; 3] = [0.95, 0.95, 0.95];
/// The yellow of the app.
const ACCENT: [f32; 3] = [1.0, 0.835, 0.133];

/// Rows from top to bottom, blue first, colours multiplied by their transparency.
pub struct Canvas<'a> {
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub height: usize,
}

/// Lines and areas on a grid of 24 by 24.
enum Shape {
    Line([f32; 4]),
    /// Centre, radius, start and length of the angle in degrees, clockwise from the right.
    Arc([f32; 5]),
    /// Corners of a convex area, clockwise.
    Area(&'static [(f32, f32)]),
}

impl Shape {
    /// How far a point is outside.
    fn distance(&self, x: f32, y: f32) -> f32 {
        match self {
            Self::Line([x1, y1, x2, y2]) => to_line((x, y), (*x1, *y1), (*x2, *y2)) - 1.0,
            Self::Arc([cx, cy, radius, start, length]) => {
                let (dx, dy) = (x - cx, y - cy);
                let angle = (dy.atan2(dx).to_degrees() - start).rem_euclid(360.0);
                let away = if angle <= *length {
                    (dx.hypot(dy) - radius).abs()
                } else {
                    [*start, start + length]
                        .map(|end| {
                            let (sin, cos) = end.to_radians().sin_cos();
                            (dx - radius * cos).hypot(dy - radius * sin)
                        })
                        .into_iter()
                        .fold(f32::MAX, f32::min)
                };
                away - 1.0
            }
            Self::Area(corners) => (0..corners.len())
                .map(|index| {
                    let (a, b) = (corners[index], corners[(index + 1) % corners.len()]);
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    ((x - a.0) * dy - (y - a.1) * dx) / dx.hypot(dy)
                })
                .fold(f32::MIN, f32::max),
        }
    }
}

fn to_line(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let along = if length > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - a.0 - along * dx).hypot(p.1 - a.1 - along * dy)
}

const PLAY: &[Shape] = &[Shape::Area(&[(7.0, 4.0), (20.0, 12.0), (7.0, 20.0)])];
const PAUSE: &[Shape] = &[
    Shape::Area(&[(6.0, 4.5), (10.0, 4.5), (10.0, 19.5), (6.0, 19.5)]),
    Shape::Area(&[(14.0, 4.5), (18.0, 4.5), (18.0, 19.5), (14.0, 19.5)]),
];
const BACK: &[Shape] = &[
    Shape::Arc([12.0, 12.0, 8.5, 215.0, 290.0]),
    Shape::Line([4.0, 3.0, 4.0, 8.0]),
    Shape::Line([4.0, 8.0, 9.0, 8.0]),
];
const FORWARD: &[Shape] = &[
    Shape::Arc([12.0, 12.0, 8.5, 35.0, 290.0]),
    Shape::Line([20.0, 3.0, 20.0, 8.0]),
    Shape::Line([20.0, 8.0, 15.0, 8.0]),
];
const NEXT: &[Shape] = &[
    Shape::Area(&[(5.0, 5.0), (15.0, 12.0), (5.0, 19.0)]),
    Shape::Line([19.0, 6.0, 19.0, 18.0]),
];
const CLOSE: &[Shape] = &[
    Shape::Line([6.0, 6.0, 18.0, 18.0]),
    Shape::Line([18.0, 6.0, 6.0, 18.0]),
];
const LOCK: &[Shape] = &[
    Shape::Area(&[(5.0, 11.0), (19.0, 11.0), (19.0, 20.0), (5.0, 20.0)]),
    Shape::Arc([12.0, 8.0, 4.0, 180.0, 180.0]),
    Shape::Line([8.0, 8.0, 8.0, 11.0]),
    Shape::Line([16.0, 8.0, 16.0, 11.0]),
];
/// A window with an arrow that leads back into it.
const RETURN: &[Shape] = &[
    Shape::Line([3.0, 10.0, 3.0, 20.0]),
    Shape::Line([3.0, 20.0, 21.0, 20.0]),
    Shape::Line([21.0, 20.0, 21.0, 4.0]),
    Shape::Line([21.0, 4.0, 13.0, 4.0]),
    Shape::Line([3.0, 3.0, 12.0, 12.0]),
    Shape::Line([12.0, 12.0, 12.0, 6.5]),
    Shape::Line([12.0, 12.0, 6.5, 12.0]),
];

impl Canvas<'_> {
    /// Paints `color` over everything within `area`, as strongly as `strength` says.
    fn fill(&mut self, area: Rect, color: [f32; 3], strength: impl Fn(f32, f32) -> f32) {
        let range = |from: f32, to: f32, limit: usize| {
            (from.floor().max(0.0) as usize).min(limit)..(to.ceil().max(0.0) as usize).min(limit)
        };
        for y in range(area.y, area.y + area.h, self.height) {
            for x in range(area.x, area.x + area.w, self.width) {
                let alpha = strength(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0);
                if alpha > 0.0 {
                    let pixel = &mut self.pixels[y * self.width + x];
                    *pixel = blend(*pixel, color, alpha);
                }
            }
        }
    }

    fn round(&mut self, area: Rect, radius: f32, color: [f32; 3], strength: f32) {
        let (cx, cy) = area.middle();
        let (w, h) = (area.w / 2.0 - radius, area.h / 2.0 - radius);
        self.fill(area, color, |x, y| {
            let (dx, dy) = ((x - cx).abs() - w, (y - cy).abs() - h);
            let away = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0);
            (0.5 + radius - away).clamp(0.0, 1.0) * strength
        });
    }

    fn icon(&mut self, area: Rect, size: f32, shapes: &[Shape]) {
        let (cx, cy) = area.middle();
        let unit = size / 24.0;
        let (left, top) = (cx - size / 2.0, cy - size / 2.0);
        let area = Rect {
            x: left,
            y: top,
            w: size,
            h: size,
        };
        self.fill(area, WHITE, |x, y| {
            let (x, y) = ((x - left) / unit, (y - top) / unit);
            let away = shapes
                .iter()
                .map(|shape| shape.distance(x, y))
                .fold(f32::MAX, f32::min);
            0.5 - away * unit
        });
    }

    /// `text` holds how strongly each pixel is covered, from 0 to 255.
    pub fn text(&mut self, at: (i32, i32), text: &[u8], width: usize) {
        for (index, strength) in text.iter().enumerate().filter(|(_, s)| **s > 0) {
            let x = at.0 + (index % width) as i32;
            let y = at.1 + (index / width) as i32;
            if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
                let pixel = &mut self.pixels[y as usize * self.width + x as usize];
                *pixel = blend(*pixel, WHITE, f32::from(*strength) / 255.0);
            }
        }
    }
}

fn blend(below: u32, color: [f32; 3], alpha: f32) -> u32 {
    let [b, g, r, a] = below.to_le_bytes().map(f32::from);
    let mix = |old: f32, new: f32| (old * (1.0 - alpha) + new * 255.0 * alpha).round() as u8;
    u32::from_le_bytes([
        mix(b, color[2]),
        mix(g, color[1]),
        mix(r, color[0]),
        mix(a, 1.0),
    ])
}

/// Everything except the time.
pub fn controls(
    canvas: &mut Canvas<'_>,
    parts: &[(Part, Rect)],
    view: &View,
    hover: Option<Part>,
    scale: f32,
) {
    canvas.pixels.fill(blend(0, [0.0; 3], SHADE));
    for (part, area) in parts {
        let hovered = hover == Some(*part);
        let shapes = match part {
            Part::Seek => {
                seek_bar(canvas, *area, view, hovered, scale);
                continue;
            }
            Part::Play if view.playing => PAUSE,
            Part::Play => PLAY,
            Part::Back => BACK,
            Part::Forward => FORWARD,
            Part::Next => NEXT,
            Part::Return => RETURN,
            Part::Close => CLOSE,
            Part::Lock => LOCK,
        };
        if hovered {
            canvas.round(*area, area.w / 2.0, WHITE, 0.2);
        }
        let size = if *part == Part::Play { 32.0 } else { 20.0 };
        canvas.icon(*area, size * scale, shapes);
    }
}

fn seek_bar(canvas: &mut Canvas<'_>, area: Rect, view: &View, hovered: bool, scale: f32) {
    let thick = if hovered { 5.0 } else { 3.0 } * scale;
    let line = Rect {
        y: area.y + (area.h - thick) / 2.0,
        h: thick,
        ..area
    };
    canvas.round(line, thick / 2.0, WHITE, 0.35);
    if view.duration > 0.0 {
        let share = (view.position / view.duration).clamp(0.0, 1.0) as f32;
        let done = Rect {
            w: (line.w * share).max(thick),
            ..line
        };
        canvas.round(done, thick / 2.0, ACCENT, 1.0);
    }
}

/// What a locked window shows for a moment. Gives the place for the left end of a text below
/// that is `text_width` wide.
pub fn locked(canvas: &mut Canvas<'_>, text_width: f32, scale: f32) -> (i32, i32) {
    let (x, y) = (canvas.width as f32 / 2.0, canvas.height as f32 / 2.0);
    let (w, h) = (text_width.max(40.0 * scale) + 32.0 * scale, 84.0 * scale);
    let card = Rect {
        x: x - w / 2.0,
        y: y - h / 2.0,
        w,
        h,
    };
    canvas.round(card, 12.0 * scale, [0.0; 3], 0.7);
    let icon = Rect {
        h: 52.0 * scale,
        ..card
    };
    canvas.icon(icon, 28.0 * scale, LOCK);
    let left = x - text_width / 2.0;
    (left as i32, (card.y + 52.0 * scale) as i32)
}

/// Where the time goes: its lower left corner.
pub fn time_at(height: f32, scale: f32) -> (i32, i32) {
    ((MARGIN * scale) as i32, (height - 26.0 * scale) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::parts;

    fn painted(view: &View) -> Vec<u32> {
        let mut pixels = vec![0; 480 * 270];
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: 480,
            height: 270,
        };
        let parts = parts(480.0, 270.0, 1.0, true);
        controls(&mut canvas, &parts, view, Some(Part::Close), 1.0);
        pixels
    }

    fn brightness(pixel: u32) -> u32 {
        pixel >> 8 & 0xff
    }

    #[test]
    fn colours_never_exceed_their_transparency() {
        for pixel in painted(&View::default()) {
            let [b, g, r, a] = pixel.to_le_bytes();
            assert!(b <= a && g <= a && r <= a);
        }
    }

    #[test]
    fn shows_whether_the_film_plays() {
        let middle = 135 * 480 + 240;
        assert!(brightness(painted(&View::default())[middle]) > 200);
        // Between the two bars.
        let playing = View {
            playing: true,
            ..View::default()
        };
        assert_eq!(brightness(painted(&playing)[middle]), 0);
    }

    #[test]
    fn the_seek_bar_grows_with_the_film() {
        let accent = |position| {
            let view = View {
                position,
                duration: 100.0,
                ..View::default()
            };
            painted(&view)
                .iter()
                .filter(|pixel| (**pixel & 0xff) + 60 < (**pixel >> 16 & 0xff))
                .count()
        };
        assert!(accent(20.0) < accent(80.0));
    }

    #[test]
    fn a_locked_window_says_so_in_the_middle() {
        let mut pixels = vec![0; 480 * 270];
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: 480,
            height: 270,
        };
        let (x, y) = locked(&mut canvas, 80.0, 1.0);
        assert_eq!((x, y), (200, 145));
        // The film stays visible around it.
        assert_eq!(pixels[0], 0);
        assert!(pixels.iter().any(|pixel| brightness(*pixel) > 200));
    }

    #[test]
    fn drawing_outside_does_nothing() {
        let mut pixels = vec![0; 16];
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: 4,
            height: 4,
        };
        canvas.text((-2, 3), &[255; 9], 3);
        let far = Rect {
            x: -50.0,
            y: 90.0,
            w: 10.0,
            h: 10.0,
        };
        canvas.round(far, 2.0, WHITE, 1.0);
        assert_eq!(pixels.iter().filter(|pixel| **pixel != 0).count(), 1);
    }
}
