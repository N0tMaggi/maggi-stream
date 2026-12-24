//! Direct2D's software rasteriser, DirectWrite and the codecs of Windows.

mod canvas;
mod image;

use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub use self::canvas::{Buffer, Canvas, Gfx};
pub use self::image::{Decoding, decode_cover};
use super::Color;

impl Color {
    /// As GDI wants it, blue in the high byte.
    pub const fn bgr(self) -> u32 {
        self.rgb.swap_bytes() >> 8
    }

    fn d2d(self) -> D2D1_COLOR_F {
        let channel = |shift: u32| ((self.rgb >> shift) & 0xff) as f32 / 255.0;
        D2D1_COLOR_F {
            r: channel(16),
            g: channel(8),
            b: channel(0),
            a: self.alpha,
        }
    }
}
