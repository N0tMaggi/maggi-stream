use maggi_jellyfin::{ImageKind, ItemKind, MediaItem};

use super::media::{SECTION_GAP, Shape, row, row_placeholder, time_left};
use crate::app::Action;
use crate::app::browse::{Browse, Home, Load, Route};
use crate::format;
use crate::gfx::{Icon, Rect, Style, Weight};
use crate::ui::{ButtonKind, CONTROL_HEIGHT, Frame, theme};

const LEAD: f32 = 248.0;

pub fn draw(browse: &Browse, home: &Home, frame: &mut Frame<'_>, at: Rect) -> f32 {
    let text = frame.text;
    let failed = [&home.resume, &home.next_up]
        .into_iter()
        .find_map(|load| match load {
            Load::Failed(message) => Some(message),
            _ => None,
        });
    let failed = match &browse.libraries {
        Load::Failed(message) => Some(message),
        _ => failed,
    };
    if let Some(message) = failed {
        return frame.notice(at, text.load_failed, message, Some(Action::Reload));
    }

    let mut place = at;
    let resume = home.resume.ready().map_or(&[][..], Vec::as_slice);
    if home.resume == Load::Pending {
        let lead = Rect { h: LEAD, ..place };
        frame.canvas.fill_round(lead, 12.0, theme::SURFACE);
        place.y += LEAD + SECTION_GAP;
    }
    if let Some((first, others)) = resume.split_first() {
        lead(frame, first, Rect { h: LEAD, ..place });
        place.y += LEAD + SECTION_GAP;
        if !others.is_empty() {
            let title = text.continue_watching;
            place.y += row(frame, 0, title, None, others, Shape::Wide, place) + SECTION_GAP;
        }
    }
    match &home.next_up {
        Load::Pending => {
            place.y += row_placeholder(frame, text.next_up, Shape::Wide, place) + SECTION_GAP;
        }
        // Episodes that are being watched would otherwise appear twice.
        Load::Ready(items) if items.iter().any(|i| !resume.iter().any(|r| r.id == i.id)) => {
            let items: Vec<MediaItem> = items
                .iter()
                .filter(|item| !resume.iter().any(|other| other.id == item.id))
                .cloned()
                .collect();
            let title = text.next_up;
            place.y += row(frame, 1, title, None, &items, Shape::Wide, place) + SECTION_GAP;
        }
        _ => {}
    }

    let libraries = browse.libraries.ready().map_or(&[][..], Vec::as_slice);
    for (number, (library, items)) in libraries.iter().zip(&home.latest).enumerate() {
        let title = (text.latest_in)(&library.name);
        match items {
            Load::Pending => {
                place.y += row_placeholder(frame, &title, Shape::Poster, place) + SECTION_GAP;
            }
            Load::Ready(items) if !items.is_empty() => {
                let link = Action::Open(Route::Library(library.id.clone()));
                let id = number as u32 + 2;
                place.y +=
                    row(frame, id, &title, Some(link), items, Shape::Poster, place) + SECTION_GAP;
            }
            _ => {}
        }
    }
    if browse.libraries.ready().is_some_and(Vec::is_empty) {
        place.y += frame.notice(place, text.nothing_found, text.no_libraries, None);
    }
    place.y - at.y
}

/// The title that was watched last.
fn lead(frame: &mut Frame<'_>, item: &MediaItem, rect: Rect) {
    let text = frame.text;
    frame.canvas.fill_round(rect, 12.0, theme::SURFACE);
    let picture_width = (rect.h * 16.0 / 9.0).min(rect.w * 0.5).round();
    let mut left = rect;
    let picture = left.take_right(picture_width).inset(1.0, 1.0);
    let kinds = [ImageKind::Backdrop, ImageKind::Thumb, ImageKind::Poster];
    frame.picture(item, &kinds, picture, 11.0);
    frame.canvas.stroke_round(rect, 12.0, 1.0, theme::LINE);

    let mut place = left.inset(28.0, 24.0);
    let is_episode = item.kind == ItemKind::Episode;
    let title = item
        .series_title
        .as_ref()
        .filter(|_| is_episode)
        .unwrap_or(&item.title);
    let title_style = Style::new(24.0, theme::TEXT).weight(Weight::Semibold);
    place.y += frame.canvas.text(title, place, title_style) + 2.0;
    if is_episode {
        let line = format::full_title(item, frame.text.episode_letter);
        place.y += frame
            .canvas
            .text(&line, place, Style::new(14.0, theme::MUTED));
    }
    if let Some(overview) = &item.overview {
        let style = Style::new(14.0, theme::MUTED).lines(2);
        place.y += 10.0;
        place.y += frame.canvas.text(overview, place, style);
    }

    let bottom = rect.bottom() - 24.0 - CONTROL_HEIGHT;
    let progress = Rect::new(place.x, bottom - 40.0, place.w.min(360.0), 4.0);
    frame.progress(progress, item.progress as f32);
    if let Some(rest) = time_left(frame, item) {
        let line = progress.offset(0.0, 8.0);
        frame
            .canvas
            .text(&rest, line, Style::new(12.0, theme::MUTED));
    }
    let play = Action::Play {
        item: item.id.clone(),
        start: None,
    };
    let width = frame.button(
        (place.x, bottom),
        text.resume,
        Some(Icon::Play),
        ButtonKind::Primary,
        play,
    );
    let details = Action::Open(Route::Item(item.id.clone()));
    let at = (place.x + width + 10.0, bottom);
    frame.button(at, text.details, None, ButtonKind::Secondary, details);
}
