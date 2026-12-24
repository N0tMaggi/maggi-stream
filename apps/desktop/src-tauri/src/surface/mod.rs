//! Native window for the video, below the page.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use serde::Deserialize;

#[cfg(target_os = "linux")]
pub use linux::{Surface, monitor, prepare};
#[cfg(windows)]
pub use windows::{Surface, monitor};

/// Distance of the video area to the edges of the page in CSS pixels.
/// All zero means that it fills the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Insets {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    /// Only Linux needs it, see `page_zoom`.
    pub page_width: f64,
}

/// The video area inside the window in physical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Area {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

impl Area {
    fn size(self) -> (u32, u32) {
        (self.width as u32, self.height as u32)
    }
}

fn place(insets: Insets, (width, height): (i32, i32), scale: f64) -> Area {
    let pixels = |inset: f64, limit: i32| {
        let inset = if inset.is_finite() {
            inset.max(0.0)
        } else {
            0.0
        };
        ((inset * scale).round() as i32).clamp(0, limit)
    };
    let (left, top) = (pixels(insets.left, width), pixels(insets.top, height));
    Area {
        left,
        top,
        width: (width - pixels(insets.right, width) - left).max(0),
        height: (height - pixels(insets.bottom, height) - top).max(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(insets: [f64; 4], size: (i32, i32), scale: f64) -> [i32; 4] {
        let [left, top, right, bottom] = insets;
        let area = place(
            Insets {
                left,
                top,
                right,
                bottom,
                ..Insets::default()
            },
            size,
            scale,
        );
        [area.left, area.top, area.width, area.height]
    }

    #[test]
    fn fills_the_window_without_insets() {
        assert_eq!(placed([0.0; 4], (2560, 1440), 1.5), [0, 0, 2560, 1440]);
    }

    #[test]
    fn insets_follow_the_display_scale() {
        assert_eq!(
            placed([10.0, 20.0, 30.0, 40.0], (1000, 1000), 1.5),
            [15, 30, 940, 910]
        );
    }

    #[test]
    fn nonsense_never_gives_a_negative_size() {
        assert_eq!(
            placed([f64::NAN, -5.0, 9e9, 9e9], (100, 100), 1.0),
            [0, 0, 0, 0]
        );
        assert_eq!(
            placed([80.0, 80.0, 80.0, 80.0], (100, 100), 1.0),
            [80, 80, 0, 0]
        );
    }
}
