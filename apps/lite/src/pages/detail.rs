use maggi_jellyfin::{ImageKind, ItemKind, MediaItem, MediaItemDetails};
use maggi_preload::{Film, Status};

use super::media::{NAME, NOTE, SECTION_GAP, Shape, TITLE, play_badge, row};
use super::preload_problem;
use crate::app::Action;
use crate::app::browse::{Detail, Load, Route};
use crate::format;
use crate::gfx::{Icon, Rect, Style, Weight};
use crate::menu::Menu;
use crate::ui::{ButtonKind, CONTROL_HEIGHT, Frame, theme};

const BANNER: f32 = 260.0;
const EPISODE: f32 = 114.0;
/// Longer lines are hard to read.
const TEXT_WIDTH: f32 = 680.0;

pub fn draw(detail: &Detail, preload: &Status, frame: &mut Frame<'_>, at: Rect) -> f32 {
    let text = frame.text;
    let details = match &detail.item {
        Load::Ready(details) => details,
        Load::Failed(message) => {
            return frame.notice(at, text.load_failed, message, Some(Action::Reload));
        }
        Load::Pending => {
            let banner = Rect { h: BANNER, ..at };
            frame.canvas.fill_round(banner, 12.0, theme::SURFACE);
            return BANNER;
        }
    };
    let item = &details.item;
    let mut place = at;
    if item.images.backdrop.is_some() || item.images.thumb.is_some() {
        let banner = Rect { h: BANNER, ..place };
        frame.picture(item, &[ImageKind::Backdrop, ImageKind::Thumb], banner, 12.0);
        frame.canvas.stroke_round(banner, 12.0, 1.0, theme::LINE);
        place.y += BANNER;
    }

    let mut column = place;
    let mut poster_bottom = place.y;
    if place.w > 640.0 && item.images.poster.is_some() {
        let up = if place.y > at.y { 90.0 } else { 0.0 };
        let poster = Rect::new(place.x + 28.0, place.y - up, 192.0, 288.0);
        frame.picture(item, &[ImageKind::Poster], poster, theme::RADIUS);
        frame
            .canvas
            .stroke_round(poster, theme::RADIUS, 1.0, theme::BORDER);
        column.take_left(252.0);
        poster_bottom = poster.bottom();
    }
    column.y += 20.0;
    column.y += heading(frame, details, column);
    column.y += 16.0;
    column.y += buttons(frame, detail, details, column) + 18.0;
    let prose = Rect {
        w: column.w.min(TEXT_WIDTH),
        ..column
    };
    let style = Style::new(14.0, theme::TEXT).lines(0);
    for paragraph in [&details.tagline, &item.overview].into_iter().flatten() {
        let line = Rect {
            y: column.y,
            ..prose
        };
        column.y += frame.canvas.text(paragraph, line, style) + 10.0;
    }
    if !item.genres.is_empty() {
        let genres = item.genres.join(", ");
        column.y += frame
            .canvas
            .text(&genres, column, Style::new(14.0, theme::MUTED));
    }
    place.y = column.y.max(poster_bottom) + SECTION_GAP;

    if item.kind == ItemKind::Series {
        place.y += episodes(frame, detail, preload, place) + SECTION_GAP;
    }
    if !detail.similar.is_empty() {
        let title = text.similar;
        let items = &detail.similar;
        place.y += row(frame, 0, title, None, items, Shape::Poster, place) + SECTION_GAP;
    }
    place.y - at.y
}

fn heading(frame: &mut Frame<'_>, details: &MediaItemDetails, at: Rect) -> f32 {
    let text = frame.text;
    let item = &details.item;
    let mut place = at;
    if let (ItemKind::Episode, Some(series)) = (item.kind, &item.series_id) {
        let title = item.series_title.as_deref().unwrap_or_default();
        let style = Style::new(14.0, theme::ACCENT).weight(Weight::Medium);
        let width = frame.canvas.gfx.measure(title, &style, place.w).0 + 1.0;
        let link = Rect::new(place.x, place.y, width, 20.0);
        frame.click(link, Action::Open(Route::Item(series.clone())));
        frame.canvas.text(title, link, style);
        let code = Rect::new(link.right() + 8.0, place.y, 120.0, 20.0);
        let muted = Style::new(14.0, theme::MUTED);
        frame.canvas.text(
            &format::episode_code(item, frame.text.episode_letter),
            code,
            muted,
        );
        place.y += 24.0;
    }
    let title = Style::new(28.0, theme::TEXT)
        .weight(Weight::Semibold)
        .lines(2);
    place.y += frame.canvas.text(&item.title, place, title) + 4.0;

    let rating = item
        .community_rating
        .map(|rating| (text.rating)(&format::number(rating, 1, text.decimal_separator)));
    let runtime = item
        .runtime_seconds
        .filter(|_| item.kind != ItemKind::Series)
        .map(format::runtime);
    let facts: Vec<String> = [
        item.year.map(|year| year.to_string()),
        runtime,
        item.official_rating.clone(),
        rating,
    ]
    .into_iter()
    .flatten()
    .collect();
    let muted = Style::new(14.0, theme::MUTED);
    place.y += frame.canvas.text(&facts.join("    "), place, muted);
    place.y - at.y
}

/// Returns the height.
fn buttons(frame: &mut Frame<'_>, detail: &Detail, details: &MediaItemDetails, at: Rect) -> f32 {
    let text = frame.text;
    let item = &details.item;
    let play = |item: &MediaItem, start| Action::Play {
        item: item.id.clone(),
        start,
    };
    let mut wanted: Vec<(String, Option<Icon>, ButtonKind, Action)> = Vec::new();
    let primary = |label, action| (label, Some(Icon::Play), ButtonKind::Primary, action);
    if item.kind == ItemKind::Series {
        if let Some(episode) = detail.next_episode() {
            let code = format::episode_code(episode, frame.text.episode_letter);
            wanted.push(primary((text.play_item)(&code), play(episode, None)));
        }
    } else if !details.versions.is_empty() {
        if item.position_seconds > 0.0 {
            let label = (text.resume_at)(&format::time(item.position_seconds));
            wanted.push(primary(label, play(item, None)));
            wanted.push((
                text.start_over.into(),
                Some(Icon::RotateCcw),
                ButtonKind::Secondary,
                play(item, Some(0.0)),
            ));
        } else {
            wanted.push(primary(text.play.into(), play(item, None)));
        }
    }
    let toggle = |label: &str, icon, on, action| {
        let kind = if on {
            ButtonKind::Active
        } else {
            ButtonKind::Secondary
        };
        (label.to_owned(), Some(icon), kind, action)
    };
    wanted.push(toggle(
        text.favorite,
        Icon::Heart,
        item.favorite,
        Action::ToggleFavorite,
    ));
    wanted.push(toggle(
        text.played,
        Icon::Check,
        item.played,
        Action::TogglePlayed,
    ));

    let (mut x, mut y) = (at.x, at.y);
    for (label, icon, kind, action) in wanted {
        let width = frame.button_width(&label, icon.is_some());
        if x > at.x && x + width > at.right() {
            (x, y) = (at.x, y + CONTROL_HEIGHT + 8.0);
        }
        frame.button((x, y), &label, icon, kind, action);
        x += width + 8.0;
    }
    if details.versions.len() > 1
        && let Some(version) = details.versions.get(detail.version)
    {
        y += CONTROL_HEIGHT + 8.0;
        let width = frame.select_width(&version.name).min(at.w);
        let button = Rect::new(at.x, y, width, CONTROL_HEIGHT);
        frame.select(
            button,
            &version.name,
            Action::OpenMenu(Menu::Versions, button),
        );
    }
    y + CONTROL_HEIGHT - at.y
}

fn episodes(frame: &mut Frame<'_>, detail: &Detail, preload: &Status, at: Rect) -> f32 {
    let text = frame.text;
    let mut place = at;
    let heading = Rect { h: 36.0, ..place };
    frame.canvas.label(text.episodes, heading, TITLE);
    if let Some(season) = detail.seasons.get(detail.season) {
        let width = frame.select_width(&season.title).clamp(120.0, 260.0);
        let button = Rect::new(heading.right() - width, heading.y, width, CONTROL_HEIGHT);
        frame.select(
            button,
            &season.title,
            Action::OpenMenu(Menu::Seasons, button),
        );
        let room = Rect {
            w: button.x - heading.x - 8.0,
            ..heading
        };
        season_button(frame, preload, &season.id, room);
    }
    place.y += 48.0;
    let episodes = match &detail.episodes {
        Load::Ready(episodes) if episodes.is_empty() => {
            return 48.0 + frame.notice(place, text.nothing_found, text.no_episodes, None);
        }
        Load::Ready(episodes) => episodes.as_slice(),
        Load::Failed(message) => {
            let retry = Some(Action::Reload);
            return 48.0 + frame.notice(place, text.load_failed, message, retry);
        }
        Load::Pending => &[],
    };
    let list = Rect {
        h: EPISODE * episodes.len().max(3) as f32,
        ..place
    };
    frame.canvas.fill_round(list, 12.0, theme::SURFACE);
    frame.canvas.stroke_round(list, 12.0, 1.0, theme::LINE);
    for (index, episode) in episodes.iter().enumerate() {
        let line = Rect::new(list.x, list.y + index as f32 * EPISODE, list.w, EPISODE);
        if index > 0 {
            frame.canvas.fill(Rect { h: 1.0, ..line }, theme::LINE);
        }
        let film = preload.films.iter().find(|f| f.item_id == episode.id);
        episode_row(frame, episode, film, line);
    }
    list.bottom() - at.y
}

/// Loads the season or removes it again, at the right end of `room`.
fn season_button(frame: &mut Frame<'_>, preload: &Status, season: &str, room: Rect) {
    let text = frame.text;
    let films = || {
        let films = preload.films.iter();
        films.filter(|film| film.keep && film.season_id == season)
    };
    let (all, done) = (films().count(), films().filter(|film| film.done).count());
    let planned = preload.seasons.iter().any(|planned| planned == season);
    let asked = all > 0 || planned;
    let (label, action) = if asked {
        (text.preload_remove, Action::RemoveSeason)
    } else {
        (text.preload_season, Action::LoadSeason)
    };
    let x = room.right() - frame.button_width(label, false);
    frame.button((x, room.y), label, None, ButtonKind::Secondary, action);
    if !asked {
        return;
    }
    let problem = preload.problem.filter(|_| done < all || planned);
    let state = match problem {
        Some(problem) => preload_problem(problem, text).to_owned(),
        None if all == 0 => text.preload_starting.to_owned(),
        None => (text.preload_loaded)(done, all),
    };
    // The heading keeps its place, and a text that does not fit is cut off.
    let title = frame.canvas.gfx.measure(text.episodes, &TITLE, room.w).0 + 16.0;
    let width = frame.canvas.gfx.measure(&state, &NOTE, f32::MAX).0 + 2.0;
    let width = width.min(x - 12.0 - room.x - title);
    if width > 40.0 {
        let place = Rect::new(x - 12.0 - width, room.y, width, CONTROL_HEIGHT);
        frame.canvas.label(&state, place, NOTE);
    }
}

fn episode_row(frame: &mut Frame<'_>, episode: &MediaItem, film: Option<&Film>, line: Rect) {
    if frame.visible(line).is_empty() {
        return;
    }
    let text = frame.text;
    let mut rest = line.inset(12.0, 12.0);
    let picture = rest.take_left(160.0);
    let play = Action::Play {
        item: episode.id.clone(),
        start: None,
    };
    let hovered = frame.click(picture, play);
    frame.picture(
        episode,
        &[ImageKind::Thumb, ImageKind::Poster],
        picture,
        theme::RADIUS,
    );
    play_badge(frame, picture, 28.0, hovered);
    rest.take_left(16.0);

    let title = Rect { h: 20.0, ..rest };
    let hovered = frame.click(title, Action::Open(Route::Item(episode.id.clone())));
    let color = if hovered { theme::ACCENT } else { theme::TEXT };
    let number = episode.episode_number.map(|number| format!("{number}  "));
    let label = format!("{}{}", number.unwrap_or_default(), episode.title);
    frame.canvas.text(&label, title, Style { color, ..NAME });
    let mut y = title.bottom() + 2.0;
    if let Some(overview) = &episode.overview {
        let prose = Rect::new(rest.x, y, rest.w.min(TEXT_WIDTH), 0.0);
        y += frame.canvas.text(overview, prose, NOTE.lines(2)) + 2.0;
    }
    let runtime = episode.runtime_seconds.map(format::runtime);
    let played = episode.played.then(|| text.played.to_owned());
    let stored = film.map(|film| {
        if film.done {
            text.preload_here.to_owned()
        } else {
            (text.preload_loading)(film.percent)
        }
    });
    let facts: Vec<String> = [runtime, played, stored].into_iter().flatten().collect();
    let facts_line = Rect::new(rest.x, y, rest.w, 0.0);
    y += frame.canvas.text(&facts.join("    "), facts_line, NOTE) + 3.0;
    if episode.progress > 0.0 {
        let bar = Rect::new(rest.x, y, 160.0, 4.0);
        frame.progress(bar, episode.progress as f32);
    }
}
