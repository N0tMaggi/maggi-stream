//! Drawing into plain memory without the GPU.
//!
//! The GPU stays with mpv: a Direct3D device in this process alone would cost
//! more memory than the whole interface.

mod geometry;
mod icons;
mod image;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub use geometry::Rect;
pub use icons::Icon;
pub use image::Pixels;

#[cfg(target_os = "linux")]
pub use self::linux::{Buffer, Canvas, Decoding, Gfx, decode_cover};
#[cfg(windows)]
pub use self::windows::{Buffer, Canvas, Decoding, Gfx, decode_cover};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    rgb: u32,
    alpha: f32,
}

impl Color {
    pub const fn rgb(rgb: u32) -> Self {
        Self { rgb, alpha: 1.0 }
    }

    pub const fn with_alpha(self, alpha: f32) -> Self {
        Self { alpha, ..self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// How a text looks. Anything that does not fit ends in an ellipsis.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    pub size: f32,
    pub weight: Weight,
    pub color: Color,
    pub align: Align,
    /// 0 for as many as needed.
    pub lines: u32,
}

impl Style {
    pub const fn new(size: f32, color: Color) -> Self {
        Self {
            size,
            weight: Weight::Regular,
            color,
            align: Align::Left,
            lines: 1,
        }
    }

    pub const fn weight(self, weight: Weight) -> Self {
        Self { weight, ..self }
    }

    pub const fn align(self, align: Align) -> Self {
        Self { align, ..self }
    }

    pub const fn lines(self, lines: u32) -> Self {
        Self { lines, ..self }
    }

    pub fn line_height(&self) -> f32 {
        (self.size * 1.43).round()
    }
}
