use std::cell::RefCell;

use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_BRUSH_PROPERTIES,
    D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Factory, ID2D1PathGeometry,
    ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWriteCreateFactory, IDWriteFactory, IDWriteInlineObject, IDWriteTextFormat, IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICImagingFactory,
    WICBitmapCacheOnLoad, WICBitmapLockRead,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{HSTRING, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::gfx::{Align, Color, Icon, Pixels, Rect, Style, Weight};

const PIXEL_FORMAT: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT {
    format: DXGI_FORMAT_B8G8R8A8_UNORM,
    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
};

/// Size and weight of a text format with its ellipsis.
type Font = ((u32, Weight), IDWriteTextFormat, IDWriteInlineObject);

/// Everything that outlives a single paint. Belongs to the window thread.
pub struct Gfx {
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    wic: IWICImagingFactory,
    round_caps: ID2D1StrokeStyle,
    family: HSTRING,
    fonts: RefCell<Vec<Font>>,
    icons: RefCell<Vec<(Icon, ID2D1PathGeometry)>>,
}

impl Gfx {
    /// COM must be ready on this thread.
    pub fn new() -> Result<Self> {
        // SAFETY: plain factory calls with valid arguments.
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let round_caps = d2d.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    ..Default::default()
                },
                None,
            )?;
            Ok(Self {
                family: system_font(&dwrite)?,
                d2d,
                dwrite,
                wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
                round_caps,
                fonts: RefCell::default(),
                icons: RefCell::default(),
            })
        }
    }

    /// Nothing is kept here that is worth giving back.
    pub fn rest(&self) {}

    /// Width and height that `text` takes when it may be at most `width` wide.
    pub fn measure(&self, text: &str, style: &Style, width: f32) -> (f32, f32) {
        self.layout(text, style, width)
            .map_or((0.0, 0.0), |(_, size)| size)
    }

    fn font(&self, style: &Style) -> Result<(IDWriteTextFormat, IDWriteInlineObject)> {
        let key = ((style.size * 4.0) as u32, style.weight);
        let mut fonts = self.fonts.borrow_mut();
        if let Some((_, format, ellipsis)) = fonts.iter().find(|(known, ..)| *known == key) {
            return Ok((format.clone(), ellipsis.clone()));
        }
        let weight = match style.weight {
            Weight::Regular => 400,
            Weight::Medium => 500,
            Weight::Semibold => 600,
        };
        // SAFETY: plain calls with valid arguments.
        let (format, ellipsis) = unsafe {
            let format = self.dwrite.CreateTextFormat(
                &self.family,
                None,
                DWRITE_FONT_WEIGHT(weight),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                style.size,
                w!(""),
            )?;
            // Ascent and descent of Segoe UI, centred in the line.
            let line = style.line_height();
            let baseline = (line - 1.33 * style.size) / 2.0 + 1.08 * style.size;
            format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, baseline)?;
            let ellipsis = self.dwrite.CreateEllipsisTrimmingSign(&format)?;
            (format, ellipsis)
        };
        fonts.push((key, format.clone(), ellipsis.clone()));
        Ok((format, ellipsis))
    }

    fn layout(
        &self,
        text: &str,
        style: &Style,
        width: f32,
    ) -> Result<(IDWriteTextLayout, (f32, f32))> {
        let (format, ellipsis) = self.font(style)?;
        let text: Vec<u16> = text.encode_utf16().collect();
        let height = if style.lines == 0 {
            f32::MAX
        } else {
            style.line_height() * style.lines as f32
        };
        // SAFETY: plain calls with valid arguments.
        unsafe {
            let layout = self
                .dwrite
                .CreateTextLayout(&text, &format, width.max(0.0), height)?;
            if style.lines == 1 {
                layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            layout.SetTextAlignment(match style.align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                ..Default::default()
            };
            layout.SetTrimming(&trimming, &ellipsis)?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            Ok((layout, (metrics.width.ceil(), metrics.height.min(height))))
        }
    }

    fn icon(&self, icon: Icon) -> Result<ID2D1PathGeometry> {
        let mut icons = self.icons.borrow_mut();
        if let Some((_, geometry)) = icons.iter().find(|(known, _)| *known == icon) {
            return Ok(geometry.clone());
        }
        let geometry = outline(&self.d2d, icon.path())?;
        icons.push((icon, geometry.clone()));
        Ok(geometry)
    }
}

/// The interface font of Windows 11, or the one of Windows 10.
fn system_font(dwrite: &IDWriteFactory) -> Result<HSTRING> {
    let variable = HSTRING::from("Segoe UI Variable Text");
    let mut fonts = None;
    let (mut index, mut exists) = (0, false.into());
    // SAFETY: all outputs are writable.
    unsafe {
        dwrite.GetSystemFontCollection(&mut fonts, false)?;
        if let Some(fonts) = fonts {
            fonts.FindFamilyName(&variable, &mut index, &mut exists)?;
        }
    }
    Ok(if exists.as_bool() {
        variable
    } else {
        "Segoe UI".into()
    })
}

/// Builds a geometry from the commands that `icons.rs` uses.
fn outline(d2d: &ID2D1Factory, path: &str) -> Result<ID2D1PathGeometry> {
    // SAFETY: figures are opened and closed in turn, as the interface demands.
    unsafe {
        let geometry = d2d.CreatePathGeometry()?;
        let sink = geometry.Open()?;
        let mut open = false;
        for (command, n) in commands(path) {
            let point = |i: usize| Vector2 {
                X: n.get(i).copied().unwrap_or_default(),
                Y: n.get(i + 1).copied().unwrap_or_default(),
            };
            match command {
                'M' => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink.BeginFigure(point(0), D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                }
                'L' => sink.AddLine(point(0)),
                'C' => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: point(0),
                    point2: point(2),
                    point3: point(4),
                }),
                _ => {
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    open = false;
                }
            }
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close()?;
        Ok(geometry)
    }
}

/// Splits `M1 2L3 4Z` into letters and their numbers.
fn commands(path: &str) -> impl Iterator<Item = (char, Vec<f32>)> {
    path.char_indices()
        .filter(|(_, c)| c.is_ascii_uppercase())
        .map(|(at, command)| {
            let rest = &path[at + 1..];
            let end = rest
                .find(|c: char| c.is_ascii_uppercase())
                .unwrap_or(rest.len());
            let numbers = rest[..end].split(' ').filter_map(|n| n.parse().ok());
            (command, numbers.collect())
        })
}

/// Memory of a window or of the part of it that is being painted.
pub struct Buffer {
    bitmap: IWICBitmap,
    width: u32,
    height: u32,
}

impl Buffer {
    pub fn new(gfx: &Gfx, width: u32, height: u32) -> Result<Self> {
        // SAFETY: plain call with valid arguments.
        let bitmap = unsafe {
            gfx.wic.CreateBitmap(
                width,
                height,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )?
        };
        Ok(Self {
            bitmap,
            width,
            height,
        })
    }

    pub fn fits(&self, width: u32, height: u32) -> bool {
        (self.width, self.height) == (width, height)
    }

    /// Hands the finished rows to `show`, premultiplied BGRA without padding.
    pub fn read(&self, show: impl FnOnce(&[u8])) -> Result<()> {
        let (mut size, mut data) = (0, std::ptr::null_mut());
        // SAFETY: the pointer stays valid while the lock is held, which is
        // until the end of this function.
        unsafe {
            let lock = self
                .bitmap
                .Lock(std::ptr::null(), WICBitmapLockRead.0 as u32)?;
            lock.GetDataPointer(&mut size, &mut data)?;
            show(std::slice::from_raw_parts(data, size as usize));
        }
        Ok(())
    }
}

/// One paint. Coordinates are device independent pixels of the whole pane,
/// whatever part of it `area` covers.
pub struct Canvas<'a> {
    pub gfx: &'a Gfx,
    target: ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    area: Rect,
}

impl<'a> Canvas<'a> {
    pub fn begin(gfx: &'a Gfx, buffer: &Buffer, area: Rect, scale: f32) -> Result<Self> {
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: PIXEL_FORMAT,
            dpiX: 96.0 * scale,
            dpiY: 96.0 * scale,
            ..Default::default()
        };
        // SAFETY: the bitmap has the announced format and outlives the target,
        // which holds a reference to it.
        unsafe {
            let target = gfx
                .d2d
                .CreateWicBitmapRenderTarget(&buffer.bitmap, &properties)?;
            let brush = target.CreateSolidColorBrush(&Color::rgb(0).d2d(), None)?;
            target.BeginDraw();
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            target.SetTransform(&Matrix3x2::translation(-area.x, -area.y));
            target.Clear(Some(&Color::rgb(0).with_alpha(0.0).d2d()));
            Ok(Self {
                gfx,
                target,
                brush,
                area,
            })
        }
    }

    pub fn finish(self) -> Result<()> {
        // SAFETY: matches `BeginDraw` in `begin`.
        unsafe { self.target.EndDraw(None, None) }
    }

    /// Whether anything inside `rect` can end up in this paint.
    pub fn touches(&self, rect: &Rect) -> bool {
        !self.area.intersect(rect).is_empty()
    }

    fn paint(&self, color: Color) -> &ID2D1SolidColorBrush {
        // SAFETY: the brush belongs to this target.
        unsafe { self.brush.SetColor(&color.d2d()) };
        &self.brush
    }

    pub fn fill(&self, rect: Rect, color: Color) {
        if self.touches(&rect) {
            // SAFETY: called between `BeginDraw` and `EndDraw`, like all drawing below.
            unsafe { self.target.FillRectangle(&d2d(rect), self.paint(color)) };
        }
    }

    pub fn fill_round(&self, rect: Rect, radius: f32, color: Color) {
        if self.touches(&rect) {
            // SAFETY: see `fill`.
            unsafe {
                self.target
                    .FillRoundedRectangle(&rounded(rect, radius), self.paint(color));
            }
        }
    }

    /// The line lies completely inside of `rect`.
    pub fn stroke_round(&self, rect: Rect, radius: f32, width: f32, color: Color) {
        if self.touches(&rect) {
            let inner = rect.inset(width / 2.0, width / 2.0);
            let shape = rounded(inner, radius - width / 2.0);
            // SAFETY: see `fill`.
            unsafe {
                self.target
                    .DrawRoundedRectangle(&shape, self.paint(color), width, None);
            }
        }
    }

    pub fn fill_circle(&self, (x, y): (f32, f32), radius: f32, color: Color) {
        let ellipse = D2D1_ELLIPSE {
            point: Vector2 { X: x, Y: y },
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: see `fill`.
        unsafe { self.target.FillEllipse(&ellipse, self.paint(color)) };
    }

    /// Draws at the top left of `rect` and returns the height it took.
    pub fn text(&self, text: &str, rect: Rect, style: Style) -> f32 {
        if style.lines == 1 {
            let line = style.line_height();
            if !self.touches(&Rect { h: line, ..rect }) {
                return line;
            }
        }
        let Ok((layout, (_, height))) = self.gfx.layout(text, &style, rect.w) else {
            return 0.0;
        };
        if self.touches(&Rect { h: height, ..rect }) {
            let origin = Vector2 {
                X: rect.x,
                Y: rect.y,
            };
            // SAFETY: see `fill`.
            unsafe {
                self.target.DrawTextLayout(
                    origin,
                    &layout,
                    self.paint(style.color),
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
        height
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
        let Ok(geometry) = self.gfx.icon(icon) else {
            return;
        };
        // SAFETY: see `fill`. The previous transform is put back.
        unsafe {
            let mut before = Matrix3x2::identity();
            self.target.GetTransform(&mut before);
            let grid = Matrix3x2 {
                M11: rect.w / 24.0,
                M22: rect.h / 24.0,
                M31: rect.x,
                M32: rect.y,
                ..Default::default()
            };
            self.target.SetTransform(&(grid * before));
            let brush = self.paint(color);
            if filled {
                self.target.FillGeometry(&geometry, brush, None);
            }
            self.target
                .DrawGeometry(&geometry, brush, 2.0, &self.gfx.round_caps);
            self.target.SetTransform(&before);
        }
    }

    pub fn image(&self, pixels: &Pixels, rect: Rect, radius: f32) -> Result<()> {
        if !self.touches(&rect) {
            return Ok(());
        }
        let size = D2D_SIZE_U {
            width: pixels.width,
            height: pixels.height,
        };
        let properties = D2D1_BITMAP_PROPERTIES {
            pixelFormat: PIXEL_FORMAT,
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let place = D2D1_BRUSH_PROPERTIES {
            opacity: 1.0,
            transform: Matrix3x2 {
                M11: rect.w / pixels.width as f32,
                M22: rect.h / pixels.height as f32,
                M31: rect.x,
                M32: rect.y,
                ..Default::default()
            },
        };
        let clamp = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        };
        // SAFETY: `data` holds `height` rows of `width` pixels, which are copied.
        unsafe {
            let bitmap = self.target.CreateBitmap(
                size,
                Some(pixels.data.as_ptr().cast()),
                pixels.width * 4,
                &properties,
            )?;
            let brush = self
                .target
                .CreateBitmapBrush(&bitmap, Some(&clamp), Some(&place))?;
            self.target
                .FillRoundedRectangle(&rounded(rect, radius), &brush);
        }
        Ok(())
    }

    pub fn push_clip(&self, rect: Rect) {
        // SAFETY: see `fill`. `pop_clip` follows in the same paint.
        unsafe {
            self.target
                .PushAxisAlignedClip(&d2d(rect), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_clip(&self) {
        // SAFETY: matches `push_clip`.
        unsafe { self.target.PopAxisAlignedClip() };
    }
}

fn d2d(rect: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: rect.x,
        top: rect.y,
        right: rect.right(),
        bottom: rect.bottom(),
    }
}

fn rounded(rect: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: d2d(rect),
        radiusX: radius,
        radiusY: radius,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_outlines_into_commands() {
        let parts: Vec<_> = commands("M1 2.5L-3 4Z").collect();
        assert_eq!(
            parts,
            [('M', vec![1.0, 2.5]), ('L', vec![-3.0, 4.0]), ('Z', vec![])]
        );
    }
}
