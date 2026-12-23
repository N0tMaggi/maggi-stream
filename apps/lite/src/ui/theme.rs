//! Colours of the brand, the same tokens as in `apps/web`.

use crate::gfx::Color;

pub const BG: Color = Color::rgb(0x0d0d0d);
pub const SURFACE: Color = Color::rgb(0x1c1c1c);
pub const RAISED: Color = Color::rgb(0x2a2a2a);
pub const LINE: Color = Color::rgb(0x2e2e2e);
pub const BORDER: Color = Color::rgb(0x484848);
pub const ACCENT: Color = Color::rgb(0xffd522);
pub const ACCENT_HOVER: Color = Color::rgb(0xb89a16);
pub const ON_ACCENT: Color = Color::rgb(0x0d0d0d);
pub const TEXT: Color = Color::rgb(0xf5f5f5);
pub const MUTED: Color = Color::rgb(0xa3a3a3);
pub const DANGER: Color = Color::rgb(0xe5484d);
pub const DANGER_TEXT: Color = Color::rgb(0xff7a7e);

/// Behind the controls over the picture.
pub const OVERLAY: Color = BG.with_alpha(0.86);
pub const RADIUS: f32 = 8.0;
