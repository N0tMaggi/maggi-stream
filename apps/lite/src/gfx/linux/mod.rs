//! An own rasteriser for the few shapes the app has. Text is laid out by
//! `cosmic-text` with Inter, the font of the brand.

mod canvas;
mod fonts;
mod image;
mod text;

pub use self::canvas::{Buffer, Canvas, Gfx};
pub use self::image::{Decoding, decode_cover};

impl super::Color {
    /// As X11 wants it for windows and lines.
    pub const fn pixel(self) -> u32 {
        self.rgb
    }
}
