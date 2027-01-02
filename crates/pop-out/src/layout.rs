//! Where everything is, without any calls to the system.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Return,
    Close,
    Lock,
    Back,
    Play,
    Forward,
    Next,
    Seek,
}

/// In physical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn middle(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// Narrower than this, the controls would lie on top of each other.
const MIN_WIDTH: f32 = 288.0;
const MIN_HEIGHT: f32 = 128.0;

/// The line of the seek bar starts and ends this far from the window's edges.
pub const MARGIN: f32 = 14.0;

/// The smallest window for a film of this shape, in physical pixels.
pub fn smallest(aspect: f64, scale: f32) -> (i32, i32) {
    let width = f64::from(MIN_WIDTH).max(f64::from(MIN_HEIGHT) * aspect);
    let pixels = |length: f64| (length * f64::from(scale)).ceil() as i32;
    (pixels(width), pixels(width / aspect))
}

/// All parts that react to the pointer.
pub fn parts(width: f32, height: f32, scale: f32, next: bool) -> Vec<(Part, Rect)> {
    let square = |x: f32, y: f32, size: f32| Rect {
        x: x - size / 2.0,
        y: y - size / 2.0,
        w: size,
        h: size,
    };
    let edge = 24.0 * scale;
    let (small, large, step) = (36.0 * scale, 52.0 * scale, 54.0 * scale);
    let (x, y) = (width / 2.0, height / 2.0);
    let mut parts = vec![
        (Part::Return, square(edge, edge, small)),
        (Part::Close, square(width - edge, edge, small)),
        (Part::Lock, square(width - edge - 40.0 * scale, edge, small)),
        (Part::Back, square(x - step, y, small)),
        (Part::Play, square(x, y, large)),
        (Part::Forward, square(x + step, y, small)),
        (
            Part::Seek,
            Rect {
                x: MARGIN * scale,
                y: height - 24.0 * scale,
                w: (width - 2.0 * MARGIN * scale).max(1.0),
                h: 18.0 * scale,
            },
        ),
    ];
    if next {
        parts.push((Part::Next, square(x + 1.8 * step, y, small)));
    }
    parts
}

pub fn part_at(parts: &[(Part, Rect)], point: (f32, f32)) -> Option<Part> {
    parts
        .iter()
        .find(|(_, rect)| rect.contains(point))
        .map(|(part, _)| *part)
}

/// Which edge or corner is at a point: -1, 0 or 1 for each direction.
pub fn edge_at((x, y): (f32, f32), (width, height): (f32, f32), border: f32) -> (i32, i32) {
    let side = |at: f32, length: f32, reach: f32| {
        if at < reach {
            -1
        } else if at >= length - reach {
            1
        } else {
            0
        }
    };
    let (across, down) = (side(x, width, border), side(y, height, border));
    if (across, down) == (0, 0) {
        return (0, 0);
    }
    // Corners are easier to hit than their thin border.
    let wide = border * 2.5;
    (side(x, width, wide), side(y, height, wide))
}

/// Place of the window on the screen, also as it is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Place {
    /// With the shape of the film, at the same width and lower edge.
    pub fn shaped(self, aspect: f64) -> Self {
        let height = (f64::from(self.width) / aspect).round() as i32;
        Self {
            y: self.y + self.height - height,
            height,
            ..self
        }
    }

    /// Moves, and if necessary shrinks, the window so that all of it is inside `area`.
    pub fn inside(self, area: Self) -> Self {
        let fit = (f64::from(area.width) / f64::from(self.width.max(1)))
            .min(f64::from(area.height) / f64::from(self.height.max(1)))
            .min(1.0);
        let width = (f64::from(self.width) * fit) as i32;
        let height = (f64::from(self.height) * fit) as i32;
        Self {
            x: self
                .x
                .clamp(area.x, (area.x + area.width - width).max(area.x)),
            y: self
                .y
                .clamp(area.y, (area.y + area.height - height).max(area.y)),
            width,
            height,
        }
    }

    /// Lower right corner of `area`.
    pub fn first(area: Self, scale: f32) -> Self {
        let (width, gap) = ((480.0 * scale) as i32, (24.0 * scale) as i32);
        let height = width * 9 / 16;
        Self {
            x: area.x + area.width - width - gap,
            y: area.y + area.height - height - gap,
            width,
            height,
        }
        .inside(area)
    }

    /// After an edge was dragged by some pixels. Keeps the shape and the opposite edge.
    /// `edge` is the one from [`edge_at`].
    pub fn dragged(
        self,
        (across, down): (i32, i32),
        by: (i32, i32),
        aspect: f64,
        smallest: i32,
    ) -> Self {
        // The upper and lower edge change the width, everything else the height.
        let width = if across == 0 {
            (f64::from(self.height + down * by.1) * aspect).round() as i32
        } else {
            self.width + across * by.0
        };
        let width = width.max(smallest);
        let height = (f64::from(width) / aspect).round() as i32;
        Self {
            x: if across < 0 {
                self.x + self.width - width
            } else {
                self.x
            },
            y: if down < 0 {
                self.y + self.height - height
            } else {
                self.y
            },
            width,
            height,
        }
    }
}

/// What the window remembers until the next time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    #[serde(flatten)]
    pub place: Place,
    /// Whether the mouse goes through the window.
    #[serde(default)]
    pub locked: bool,
}

/// Only shapes a film can have. Anything else would give a useless window.
pub fn sane_aspect(aspect: Option<f64>) -> f64 {
    aspect
        .filter(|aspect| aspect.is_finite())
        .map_or(16.0 / 9.0, |aspect| aspect.clamp(0.5, 3.0))
}

pub fn time(seconds: f64) -> String {
    let seconds = if seconds.is_finite() {
        seconds.max(0.0) as u64
    } else {
        0
    };
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Place = Place {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };

    fn place(x: i32, y: i32, width: i32, height: i32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn parts_do_not_overlap_in_the_smallest_window() {
        for (scale, aspect) in [(1.0, 0.5), (1.0, 16.0 / 9.0), (1.5, 2.4), (2.0, 3.0)] {
            let (width, height) = smallest(aspect, scale);
            let (width, height) = (width as f32, height as f32);
            let parts = parts(width, height, scale, true);
            for (index, (part, a)) in parts.iter().enumerate() {
                assert!(a.x >= 0.0 && a.x + a.w <= width, "{part:?}");
                assert!(a.y >= 0.0 && a.y + a.h <= height, "{part:?}");
                for (other, b) in &parts[index + 1..] {
                    let apart = a.x + a.w <= b.x
                        || b.x + b.w <= a.x
                        || a.y + a.h <= b.y
                        || b.y + b.h <= a.y;
                    assert!(apart, "{part:?} and {other:?}");
                }
            }
        }
    }

    #[test]
    fn finds_parts_and_edges() {
        let parts = parts(480.0, 270.0, 1.0, false);
        assert_eq!(part_at(&parts, (240.0, 135.0)), Some(Part::Play));
        assert_eq!(part_at(&parts, (240.0, 60.0)), None);
        assert_eq!(part_at(&parts, (460.0, 20.0)), Some(Part::Close));
        let size = (480.0, 270.0);
        assert_eq!(edge_at((240.0, 135.0), size, 6.0), (0, 0));
        assert_eq!(edge_at((2.0, 135.0), size, 6.0), (-1, 0));
        assert_eq!(edge_at((478.0, 260.0), size, 6.0), (1, 1));
        assert_eq!(edge_at((240.0, 269.0), size, 6.0), (0, 1));
    }

    #[test]
    fn starts_in_the_corner_and_comes_back_from_a_missing_monitor() {
        let first = Place::first(SCREEN, 1.0);
        assert_eq!(first, place(1416, 746, 480, 270));
        assert_eq!(
            place(2500, -300, 480, 270).inside(SCREEN),
            place(1440, 0, 480, 270)
        );
        assert_eq!(
            place(0, 0, 3840, 2160).inside(SCREEN),
            place(0, 0, 1848, 1040)
        );
    }

    #[test]
    fn keeps_the_shape_of_the_film() {
        assert_eq!(
            place(100, 100, 480, 270).shaped(2.0),
            place(100, 130, 480, 240)
        );
        let film = place(100, 100, 480, 240);
        let dragged = |edge, by| film.dragged(edge, by, 2.0, 300);
        assert_eq!(dragged((1, 0), (20, 99)), place(100, 100, 500, 250));
        assert_eq!(dragged((0, 1), (99, 10)), place(100, 100, 500, 250));
        // The opposite edges stay where they are, also at the smallest size.
        assert_eq!(dragged((-1, -1), (-20, 0)), place(80, 90, 500, 250));
        assert_eq!(dragged((-1, 1), (900, 0)), place(280, 100, 300, 150));
        assert_eq!(sane_aspect(Some(f64::NAN)), 16.0 / 9.0);
        assert_eq!(sane_aspect(Some(90.0)), 3.0);
    }

    #[test]
    fn reads_what_older_versions_have_stored() {
        let old = r#"{"x":1,"y":2,"width":480,"height":270}"#;
        let memory: Memory = serde_json::from_str(old).unwrap();
        assert_eq!(
            (memory.place, memory.locked),
            (place(1, 2, 480, 270), false)
        );
        let locked = Memory {
            locked: true,
            ..memory
        };
        let text = serde_json::to_string(&locked).unwrap();
        assert_eq!(serde_json::from_str::<Memory>(&text).unwrap(), locked);
        // Older versions find their place in it, too.
        assert_eq!(serde_json::from_str::<Place>(&text).unwrap(), memory.place);
    }

    #[test]
    fn writes_times() {
        assert_eq!(time(65.9), "1:05");
        assert_eq!(time(3723.0), "1:02:03");
        assert_eq!(time(f64::NAN), "0:00");
    }
}
