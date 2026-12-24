use std::collections::HashMap;
use std::rc::Rc;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, LayoutGlyph,
    Metrics, Shaping, SwashCache, SwashContent, SwashImage, Weight as FontWeight, Wrap,
};

use super::fonts::{self, Fallback};
use crate::gfx::{Style, Weight};

/// More are only needed by pages with very much text.
const MAX_LAYOUTS: usize = 600;
const MAX_GLYPHS: usize = 1500;

/// Ascent and descent of Inter for a font size of 1.
const ASCENT: f32 = 0.969;
const DESCENT: f32 = 0.241;

pub struct Line {
    pub glyphs: Box<[LayoutGlyph]>,
    /// From the top of the text to the baseline.
    pub baseline: f32,
    pub width: f32,
}

pub struct Layout {
    pub lines: Vec<Line>,
    pub width: f32,
    pub height: f32,
}

#[derive(PartialEq, Eq, Hash)]
struct Key {
    text: Box<str>,
    size: u32,
    weight: Weight,
    lines: u32,
    width: u32,
}

/// A glyph as coverage or as premultiplied BGRA.
pub struct Glyph {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub colored: bool,
    pub data: Vec<u8>,
}

pub struct TextEngine {
    fonts: FontSystem,
    fallback: Fallback,
    swash: SwashCache,
    layouts: HashMap<Key, Rc<Layout>>,
    glyphs: HashMap<CacheKey, Option<Rc<Glyph>>>,
}

impl TextEngine {
    pub fn new() -> Self {
        Self {
            fonts: fonts::system(),
            fallback: Fallback::default(),
            swash: SwashCache::new(),
            layouts: HashMap::new(),
            glyphs: HashMap::new(),
        }
    }

    pub fn rest(&mut self) {
        self.swash = SwashCache::new();
        self.layouts = HashMap::new();
        self.glyphs = HashMap::new();
    }

    pub fn layout(&mut self, text: &str, style: &Style, width: f32) -> Rc<Layout> {
        let key = Key {
            text: text.into(),
            size: style.size.to_bits(),
            weight: style.weight,
            lines: style.lines,
            width: width.to_bits(),
        };
        if let Some(layout) = self.layouts.get(&key) {
            return Rc::clone(layout);
        }
        let mut layout = shape(&mut self.fonts, text, style, width);
        let missing = missing(text, &layout);
        if !missing.is_empty() && self.fallback.load(&mut self.fonts, &missing) {
            layout = shape(&mut self.fonts, text, style, width);
        }
        if self.layouts.len() >= MAX_LAYOUTS {
            self.layouts.clear();
        }
        let layout = Rc::new(layout);
        self.layouts.insert(key, Rc::clone(&layout));
        layout
    }

    /// Where the caret stands in front of the character at `at`.
    pub fn caret(&mut self, text: &str, style: &Style, at: usize) -> f32 {
        let layout = self.layout(text, style, f32::MAX);
        let Some(line) = layout.lines.first() else {
            return 0.0;
        };
        let before = |glyph: &LayoutGlyph| {
            if glyph.level.is_rtl() {
                glyph.x + glyph.w
            } else {
                glyph.x
            }
        };
        let next = line.glyphs.iter().find(|glyph| glyph.start == at);
        let end = || line.glyphs.iter().map(|g| g.x + g.w).fold(0.0, f32::max);
        next.map_or_else(end, before)
    }

    pub fn glyph(&mut self, key: CacheKey) -> Option<Rc<Glyph>> {
        if let Some(glyph) = self.glyphs.get(&key) {
            return glyph.clone();
        }
        if self.glyphs.len() >= MAX_GLYPHS {
            self.glyphs.clear();
        }
        let image = self.swash.get_image_uncached(&mut self.fonts, key);
        let glyph = image.map(|image| Rc::new(glyph(image)));
        self.glyphs.insert(key, glyph.clone());
        glyph
    }
}

fn glyph(image: SwashImage) -> Glyph {
    let colored = image.content == SwashContent::Color;
    let mut data = image.data;
    if colored {
        for pixel in data.as_chunks_mut::<4>().0 {
            let [r, g, b, a] = *pixel;
            let by_alpha = |value: u8| (u16::from(value) * u16::from(a) / 255) as u8;
            *pixel = [by_alpha(b), by_alpha(g), by_alpha(r), a];
        }
    }
    Glyph {
        left: image.placement.left,
        top: image.placement.top,
        width: image.placement.width as i32,
        colored,
        data,
    }
}

fn shape(fonts: &mut FontSystem, text: &str, style: &Style, width: f32) -> Layout {
    let line_height = style.line_height();
    let mut buffer = Buffer::new_empty(Metrics::new(style.size, line_height));
    if style.lines == 1 {
        buffer.set_wrap(Wrap::None);
    }
    if style.lines > 0 {
        let limit = EllipsizeHeightLimit::Lines(style.lines as usize);
        buffer.set_ellipsize(Ellipsize::End(limit));
    }
    buffer.set_size(Some(width), None);
    let weight = match style.weight {
        Weight::Regular => FontWeight::NORMAL,
        Weight::Medium => FontWeight::MEDIUM,
        Weight::Semibold => FontWeight::SEMIBOLD,
    };
    let attributes = Attrs::new().family(Family::Name("Inter")).weight(weight);
    // The canvas aligns the lines, it knows their width.
    let align = Some(cosmic_text::Align::Left);
    buffer.set_text(text, &attributes, Shaping::Advanced, align);
    buffer.shape_until_scroll(fonts, false);

    let baseline = (line_height - (ASCENT + DESCENT) * style.size) / 2.0 + ASCENT * style.size;
    let most = if style.lines == 0 {
        usize::MAX
    } else {
        style.lines as usize
    };
    let lines: Vec<Line> = buffer
        .layout_runs()
        .take(most)
        .enumerate()
        .map(|(index, run)| {
            let mut glyphs: Box<[LayoutGlyph]> = run.glyphs.into();
            // The space between two lines may end up at the start of the second.
            let space = |glyph: &&LayoutGlyph| run.text[glyph.start..glyph.end].trim().is_empty();
            let indent: f32 = if index > 0 && !run.rtl {
                glyphs.iter().take_while(space).map(|glyph| glyph.w).sum()
            } else {
                0.0
            };
            for glyph in &mut glyphs {
                glyph.x -= indent;
            }
            Line {
                glyphs,
                baseline: index as f32 * line_height + baseline,
                width: run.line_w - indent,
            }
        })
        .collect();
    Layout {
        width: lines.iter().map(|line| line.width).fold(0.0, f32::max),
        height: lines.len().max(1) as f32 * line_height,
        lines,
    }
}

/// Characters that no open font can write.
fn missing(text: &str, layout: &Layout) -> Vec<char> {
    let mut missing = Vec::new();
    // Every paragraph counts its glyphs from its own start.
    if text.contains('\n') {
        missing.extend(text.chars().filter(|c| !c.is_ascii()));
        return missing;
    }
    for glyph in layout.lines.iter().flat_map(|line| &line.glyphs) {
        if glyph.glyph_id == 0 {
            let part = text.get(glyph.start..glyph.end).unwrap_or_default();
            missing.extend(part.chars().filter(|c| !c.is_control()));
        }
    }
    missing
}
