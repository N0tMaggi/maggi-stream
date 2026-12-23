use super::media::{Columns, poster_card};
use crate::app::browse::{Browse, Grid, Route};
use crate::app::{Action, App};
use crate::gfx::{Rect, Style, Weight};
use crate::menu::Menu;
use crate::ui::{ButtonKind, CONTROL_HEIGHT, Frame, theme};

pub fn draw(
    app: &App,
    browse: &Browse,
    grid: &Grid,
    frame: &mut Frame<'_>,
    at: Rect,
    view: Rect,
) -> f32 {
    let text = frame.text;
    let mut place = at;
    let title_style = Style::new(24.0, theme::TEXT).weight(Weight::Semibold);
    let name = browse
        .libraries
        .ready()
        .and_then(|all| {
            all.iter()
                .find(|library| matches!(&browse.route, Route::Library(id) if *id == library.id))
        })
        .map_or("", |library| library.name.as_str());
    let title = frame.canvas.gfx.measure(name, &title_style, place.w).0;
    let height = frame.canvas.text(name, place, title_style);
    if let Some(total) = grid.total {
        let count = Rect::new(place.x + title + 14.0, place.y + 2.0, 200.0, height);
        let style = Style::new(14.0, theme::MUTED);
        frame.canvas.label(&(text.titles)(total), count, style);
    }
    place.y += height + 14.0;

    let sort = format!("{}: {}", text.sort_by, app.sort_name(grid.sort));
    let button = Rect::new(place.x, place.y, frame.select_width(&sort), CONTROL_HEIGHT);
    frame.select(button, &sort, Action::OpenMenu(Menu::Sort, button));
    let mut x = button.right() + 8.0;
    for (label, on, action) in [
        (text.unplayed, grid.unplayed, Action::ToggleUnplayed),
        (text.favorites, grid.favorites, Action::ToggleFavorites),
    ] {
        let kind = if on {
            ButtonKind::Active
        } else {
            ButtonKind::Secondary
        };
        x += frame.button((x, place.y), label, None, kind, action) + 8.0;
    }
    place.y += CONTROL_HEIGHT + 24.0;

    if let Some(message) = grid.error() {
        place.y += frame.notice(place, text.load_failed, message, Some(Action::Reload));
        return place.y - at.y;
    }
    if grid.total == Some(0) {
        place.y += frame.notice(place, text.nothing_found, text.nothing_found_hint, None);
        return place.y - at.y;
    }

    let columns = Columns::new(place.w);
    // Two screens of empty cards until the size is known.
    let total = grid.total.unwrap_or(columns.count * 6);
    let row = Columns::row_height();
    let first = ((view.y - place.y) / row).max(0.0) as u32 * columns.count;
    let last = (((view.bottom() - place.y) / row).max(0.0) as u32 + 1) * columns.count;
    grid.seen.set((first, last.saturating_sub(1)));
    for index in first..last.min(total) {
        let card = columns.card(place, index);
        match grid.item(index) {
            Some(item) => poster_card(frame, item, card),
            None => {
                let picture = Rect {
                    h: card.w * 1.5,
                    ..card
                };
                frame
                    .canvas
                    .fill_round(picture, theme::RADIUS, theme::SURFACE);
            }
        }
    }
    place.y + columns.height(total) - at.y
}
