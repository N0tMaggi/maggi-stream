//! Cards and rows that several pages share.

use maggi_jellyfin::{ImageKind, ItemKind, MediaItem};

use crate::app::Action;
use crate::app::browse::Route;
use crate::format;
use crate::gfx::{Align, Icon, Rect, Style, Weight};
use crate::ui::{Frame, ScrollId, theme};

pub const TITLE: Style = Style::new(18.0, theme::TEXT).weight(Weight::Semibold);
pub const NAME: Style = Style::new(14.0, theme::TEXT).weight(Weight::Medium);
pub const NOTE: Style = Style::new(12.0, theme::MUTED);
pub const GAP: f32 = 16.0;
pub const SECTION_GAP: f32 = 36.0;
pub const HEADING: f32 = 48.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Poster,
    Wide,
}

impl Shape {
    pub const fn size(self) -> (f32, f32) {
        match self {
            Self::Poster => (152.0, 276.0),
            Self::Wide => (272.0, 212.0),
        }
    }
}

fn open(item: &MediaItem) -> Action {
    Action::Open(match item.kind {
        ItemKind::Collection | ItemKind::Folder => Route::Library(item.id.clone()),
        _ => Route::Item(item.id.clone()),
    })
}

fn border(frame: &Frame<'_>, rect: Rect, hovered: bool) {
    let color = if hovered { theme::MUTED } else { theme::LINE };
    frame.canvas.stroke_round(rect, theme::RADIUS, 1.0, color);
    if frame.focused() {
        frame
            .canvas
            .stroke_round(rect, theme::RADIUS, 2.0, theme::ACCENT);
    }
}

pub fn poster_card(frame: &mut Frame<'_>, item: &MediaItem, card: Rect) {
    if frame.visible(card).is_empty() {
        return;
    }
    let picture = Rect {
        h: card.w * 1.5,
        ..card
    };
    let hovered = frame.click(card, open(item));
    frame.picture(
        item,
        &[ImageKind::Poster, ImageKind::Thumb],
        picture,
        theme::RADIUS,
    );
    border(frame, picture, hovered);
    badge(frame, item, picture);
    if item.progress > 0.0 {
        let line = Rect::new(
            picture.x + 8.0,
            picture.bottom() - 12.0,
            picture.w - 16.0,
            4.0,
        );
        frame.progress(line, item.progress as f32);
    }
    let title = Rect::new(card.x, picture.bottom() + 6.0, card.w, 20.0);
    frame.canvas.text(&item.title, title, NAME);
    let year = item.year.map(|year| year.to_string());
    let note = match item.kind {
        ItemKind::Episode => item.series_title.clone(),
        _ => year,
    };
    frame
        .canvas
        .text(&note.unwrap_or_default(), title.offset(0.0, 20.0), NOTE);
}

fn badge(frame: &Frame<'_>, item: &MediaItem, picture: Rect) {
    let corner =
        |width: f32| Rect::new(picture.right() - width - 8.0, picture.y + 8.0, width, 24.0);
    if item.played {
        let place = corner(24.0);
        frame.canvas.fill_round(place, 12.0, theme::OVERLAY);
        frame
            .canvas
            .icon(Icon::Check, place.center(14.0, 14.0), theme::TEXT, false);
    } else if item.unplayed_count > 0 {
        let text = item.unplayed_count.to_string();
        let style = Style::new(12.0, theme::TEXT)
            .weight(Weight::Medium)
            .align(Align::Center);
        let place = corner(16.0 + 7.0 * text.len() as f32);
        frame.canvas.fill_round(place, 12.0, theme::OVERLAY);
        frame.canvas.label(&text, place, style);
    }
}

/// Landscape card. The picture plays, the title opens the details.
pub fn wide_card(frame: &mut Frame<'_>, item: &MediaItem, card: Rect) {
    if frame.visible(card).is_empty() {
        return;
    }
    let picture = Rect {
        h: (card.w * 9.0 / 16.0).round(),
        ..card
    };
    let play = Action::Play {
        item: item.id.clone(),
        start: None,
    };
    let hovered = frame.click(picture, play);
    frame.picture(
        item,
        &[ImageKind::Thumb, ImageKind::Backdrop, ImageKind::Poster],
        picture,
        theme::RADIUS,
    );
    border(frame, picture, hovered);
    play_badge(frame, picture, 34.0, hovered);
    if item.progress > 0.0 {
        let line = Rect::new(
            picture.x + 52.0,
            picture.bottom() - 27.0,
            picture.w - 64.0,
            4.0,
        );
        frame.progress(line, item.progress as f32);
    }

    let text = Rect::new(card.x, picture.bottom() + 6.0, card.w, 40.0);
    frame.click(text, open(item));
    let title = item
        .series_title
        .as_ref()
        .filter(|_| item.kind == ItemKind::Episode)
        .unwrap_or(&item.title);
    frame.canvas.text(title, text, NAME);
    let note = if item.kind == ItemKind::Episode {
        format::full_title(item, frame.text.episode_letter)
    } else {
        time_left(frame, item).unwrap_or_default()
    };
    frame.canvas.text(&note, text.offset(0.0, 20.0), NOTE);
}

pub fn play_badge(frame: &Frame<'_>, picture: Rect, size: f32, hovered: bool) {
    let place = Rect::new(picture.x + 8.0, picture.bottom() - size - 8.0, size, size);
    let (fill, sign) = if hovered {
        (theme::ACCENT, theme::ON_ACCENT)
    } else {
        (theme::OVERLAY, theme::TEXT)
    };
    let icon = (size * 0.42).round();
    frame.canvas.fill_round(place, size / 2.0, fill);
    frame.canvas.icon(
        Icon::Play,
        place.center(icon, icon).offset(1.0, 0.0),
        sign,
        true,
    );
}

pub fn time_left(frame: &Frame<'_>, item: &MediaItem) -> Option<String> {
    let rest = format::runtime(item.runtime_seconds? - item.position_seconds);
    Some(if item.progress > 0.0 {
        (frame.text.time_left)(&rest)
    } else {
        rest
    })
}

/// A heading with cards that scroll sideways. Returns the height.
pub fn row(
    frame: &mut Frame<'_>,
    number: u32,
    title: &str,
    link: Option<Action>,
    items: &[MediaItem],
    shape: Shape,
    at: Rect,
) -> f32 {
    let id = ScrollId::Row(number);
    let (width, height) = shape.size();
    let mut heading = Rect { h: 36.0, ..at };
    let scroll = frame.scrolls.get(id);
    if scroll.max > 0.0 {
        let step = at.w * 0.8;
        let forward = heading.take_right(36.0);
        let back = heading.take_right(36.0);
        if scroll.goal < scroll.max {
            arrow(
                frame,
                forward,
                Icon::ChevronRight,
                Action::ScrollRow(number, step),
            );
        }
        if scroll.goal > 0.0 {
            arrow(
                frame,
                back,
                Icon::ChevronLeft,
                Action::ScrollRow(number, -step),
            );
        }
    }
    let title_width = frame.canvas.gfx.measure(title, &TITLE, heading.w).0;
    let title_rect = Rect {
        w: title_width + 2.0,
        ..heading
    };
    let hovered = link.is_some_and(|action| frame.click(title_rect, action));
    let color = if hovered { theme::ACCENT } else { theme::TEXT };
    frame
        .canvas
        .label(title, title_rect, Style { color, ..TITLE });

    let view = Rect::new(at.x, at.y + HEADING, at.w, height);
    frame.scrolled(id, view, |frame, content| {
        for (index, item) in items.iter().enumerate() {
            let card = Rect::new(
                content.x + index as f32 * (width + GAP),
                content.y,
                width,
                height,
            );
            match shape {
                Shape::Poster => poster_card(frame, item, card),
                Shape::Wide => wide_card(frame, item, card),
            }
        }
        items.len() as f32 * (width + GAP) - GAP
    });
    HEADING + height
}

fn arrow(frame: &mut Frame<'_>, rect: Rect, icon: Icon, action: Action) {
    if frame.click(rect, action) {
        frame.canvas.fill_round(rect, theme::RADIUS, theme::RAISED);
    }
    frame
        .canvas
        .icon(icon, rect.center(18.0, 18.0), theme::TEXT, false);
}

/// Empty cards while a row is loading. Returns the height.
pub fn row_placeholder(frame: &Frame<'_>, title: &str, shape: Shape, at: Rect) -> f32 {
    let (width, height) = shape.size();
    frame.canvas.label(title, Rect { h: 36.0, ..at }, TITLE);
    let picture = match shape {
        Shape::Poster => width * 1.5,
        Shape::Wide => (width * 9.0 / 16.0).round(),
    };
    let count = ((at.w + GAP) / (width + GAP)) as u32;
    for index in 0..count {
        let x = at.x + index as f32 * (width + GAP);
        let card = Rect::new(x, at.y + HEADING, width, picture);
        frame.canvas.fill_round(card, theme::RADIUS, theme::SURFACE);
    }
    HEADING + height
}

/// Where the cards of a grid go: columns, space from card to card, row height.
pub struct Columns {
    pub count: u32,
    step: f32,
}

impl Columns {
    /// As many posters as fit, with the rest of the width between them.
    pub fn new(width: f32) -> Self {
        let (card, _) = Shape::Poster.size();
        let count = (((width + GAP) / (card + GAP)) as u32).max(1);
        let step = if count > 1 {
            (width - card) / (count - 1) as f32
        } else {
            width
        };
        Self { count, step }
    }

    pub fn row_height() -> f32 {
        Shape::Poster.size().1 + GAP
    }

    pub fn card(&self, content: Rect, index: u32) -> Rect {
        let (width, height) = Shape::Poster.size();
        Rect::new(
            (content.x + (index % self.count) as f32 * self.step).round(),
            content.y + (index / self.count) as f32 * Self::row_height(),
            width,
            height,
        )
    }

    pub fn height(&self, items: u32) -> f32 {
        items.div_ceil(self.count) as f32 * Self::row_height()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_uses_the_whole_width() {
        let columns = Columns::new(1000.0);
        assert_eq!(columns.count, 6);
        let content = Rect::new(0.0, 0.0, 1000.0, 0.0);
        assert_eq!(columns.card(content, 5).right(), 1000.0);
        assert_eq!(columns.card(content, 6).x, 0.0);
        assert_eq!(columns.height(7), 2.0 * Columns::row_height());
        assert_eq!(Columns::new(10.0).count, 1);
    }
}
