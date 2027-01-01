//! The controls above the picture.

use maggi_jellyfin::ImageKind;
use maggi_mpv::Status;
use maggi_mpv::enhance::{Engine, PictureSize};

use super::shortcuts::{self, Shortcut};
use super::{Panel, Phase, PlayerScreen};
use crate::app::{Action, App, PaneId, PlayerAction, Slider};
use crate::format;
use crate::gfx::{Align, Icon, Rect, Style, Weight};
use crate::menu::Menu;
use crate::pages::{TITLE_BAR, WINDOW_BUTTONS, picture_controls, together, window_buttons};
use crate::picture;
use crate::ui::{ButtonKind, CONTROL_HEIGHT, Drag, Frame, ScrollId, Target, theme};

pub const BAR: f32 = 84.0;
/// Room above the bar for the time at the pointer.
const BUBBLE: f32 = 26.0;
pub const PANEL: f32 = 400.0;
const SPLIT: f32 = 260.0;
const TITLE: Style = Style::new(16.0, theme::TEXT).weight(Weight::Semibold);
const TEXT: Style = Style::new(14.0, theme::TEXT);
const MUTED: Style = Style::new(14.0, theme::MUTED);

impl PlayerScreen {
    /// Adds the panes that are visible now, from bottom to top.
    pub fn panes(&self, app: &App, panes: &mut Vec<(PaneId, Rect)>) {
        let window = app.full();
        let ready = matches!(self.phase, Phase::Ready);
        let custom = app.settings().picture.values.engine == Engine::Custom;
        if self.comparing && custom && ready && !self.has_ended() {
            let picture = app.picture_rect();
            let x = picture.x + picture.w * self.split as f32 - SPLIT / 2.0;
            panes.push((PaneId::Divider, Rect::new(x, picture.y, SPLIT, picture.h)));
        }
        if self.stats_shown && self.stats.is_some() {
            panes.push((PaneId::Stats, Rect::new(16.0, 72.0, 300.0, 116.0)));
        }
        let panel = if self.panel.is_some() {
            PANEL.min(window.w)
        } else {
            0.0
        };
        let left = Rect {
            w: window.w - panel,
            ..window
        };
        if self.controls_shown {
            panes.push((
                PaneId::Top,
                Rect {
                    h: TITLE_BAR,
                    ..left
                },
            ));
            let bar = Rect::new(0.0, window.h - BAR - BUBBLE, left.w, BAR + BUBBLE);
            panes.push((PaneId::Bar, bar));
        }
        if self.offers_next() && app.has_next() {
            let width = app.button_width(app.text.next_episode) + 44.0;
            let place = Rect::new(
                left.right() - width - 20.0,
                window.h - BAR - BUBBLE - 44.0,
                width,
                40.0,
            );
            panes.push((PaneId::Offer, place));
        }
        if let Some((width, height)) = self.center_size(app) {
            panes.push((PaneId::Center, left.center(width, height)));
        }
        if self.panel.is_some() {
            let place = Rect::new(left.right(), 0.0, panel, window.h);
            panes.push((PaneId::Panel, place));
        }
    }

    /// Size of what is in the middle of the picture, if anything.
    fn center_size(&self, app: &App) -> Option<(f32, f32)> {
        if self.help_shown {
            return Some((400.0, 72.0 + 26.0 * shortcuts::COUNT as f32));
        }
        match &self.phase {
            Phase::Failed(message) => {
                let style = MUTED.align(Align::Center).lines(0);
                let text = app.measure(message, &style, 372.0).1;
                Some((420.0, 142.0 + text))
            }
            Phase::Ready if self.has_ended() && !continues(app) => {
                let next = self.next.is_some() && app.has_next();
                Some((420.0, if next { 340.0 } else { 84.0 }))
            }
            Phase::Ready if self.has_ended() => Some((120.0, 44.0)),
            Phase::Ready if !matches!(self.state.status, Status::Loading | Status::Buffering) => {
                let company = &app.together;
                let waiting = company.waiting && company.is_in_step();
                waiting.then(|| together::waiting_size(app))
            }
            _ => Some((120.0, 44.0)),
        }
    }
}

/// At the end of an episode the group goes on with the next one without a question.
fn continues(app: &App) -> bool {
    app.together.is_in_step() && app.has_next()
}

pub fn draw(app: &App, frame: &mut Frame<'_>, pane: PaneId, rect: Rect) {
    let Some(player) = &app.player else { return };
    match pane {
        PaneId::Top => top(app, player, frame, rect),
        PaneId::Bar => bar(app, player, frame, rect),
        PaneId::Center => center(app, player, frame, rect),
        PaneId::Panel => panel(app, frame, rect),
        PaneId::Divider => divider(app, frame, rect),
        PaneId::Stats => stats(player, frame, rect),
        PaneId::Offer => offer(frame, rect),
        PaneId::Page | PaneId::Hint | PaneId::Menu(_) | PaneId::Tip => {}
    }
}

/// The next episode and a cross to get rid of the offer.
fn offer(frame: &mut Frame<'_>, rect: Rect) {
    let label = frame.text.next_episode;
    let next = Action::Player(PlayerAction::Next);
    let icon = Some(Icon::SkipForward);
    let at = (rect.x, rect.y + (rect.h - CONTROL_HEIGHT) / 2.0);
    let width = frame.button(at, label, icon, ButtonKind::Primary, next);
    let place = Rect::new(rect.x + width + 4.0, at.1, CONTROL_HEIGHT, CONTROL_HEIGHT);
    frame
        .canvas
        .fill_round(place, theme::RADIUS, theme::OVERLAY);
    let hide = Action::Player(PlayerAction::HideOffer);
    frame.icon_button(place, Icon::X, frame.text.close, hide, false);
}

fn top(app: &App, player: &PlayerScreen, frame: &mut Frame<'_>, rect: Rect) {
    frame.canvas.fill(rect, theme::OVERLAY);
    frame.hot(rect, Target::Caption, None);
    let mut inner = rect.inset(12.0, 10.0);
    let back = inner.take_left(36.0);
    let leave = Action::Player(PlayerAction::Leave);
    let tip = frame.text.back;
    frame.icon_button(back, Icon::ArrowLeft, tip, leave, false);
    inner.x += 10.0;
    // The panel has the buttons while it is open.
    if player.panel.is_none() {
        window_buttons(app, frame, rect);
        inner.w -= WINDOW_BUTTONS;
    }
    if let Some(details) = &player.details {
        let item = &details.item;
        match &item.series_title {
            Some(series) if item.episode_number.is_some() => {
                let title = Style::new(14.0, theme::TEXT).weight(Weight::Semibold);
                frame.canvas.text(series, inner.offset(0.0, -2.0), title);
                let line = inner.offset(0.0, 18.0);
                let note = Style::new(12.0, theme::MUTED);
                frame.canvas.text(
                    &format::full_title(item, frame.text.episode_letter),
                    line,
                    note,
                );
            }
            _ => frame.canvas.label(&item.title, inner, TITLE),
        }
    }
}

fn bar(app: &App, player: &PlayerScreen, frame: &mut Frame<'_>, mut rect: Rect) {
    let text = frame.text;
    rect.take_top(BUBBLE);
    frame.canvas.fill(rect, theme::OVERLAY);
    frame.hot(rect, Target::Nothing, None);
    let inner = rect.inset(20.0, 0.0);
    seek_bar(
        app,
        player,
        frame,
        Rect::new(inner.x, rect.y + 8.0, inner.w, 20.0),
    );

    let mut line = Rect::new(inner.x - 8.0, rect.y + 36.0, inner.w + 16.0, 36.0);
    let button = |frame: &mut Frame<'_>, rect, icon, tip, action| {
        frame.icon_button(rect, icon, tip, Action::Player(action), false);
    };
    let (icon, tip) = if app.is_playing() {
        (Icon::Pause, text.pause)
    } else {
        (Icon::Play, text.play)
    };
    button(
        frame,
        line.take_left(36.0),
        icon,
        tip,
        PlayerAction::TogglePlay,
    );
    line.take_left(4.0);
    let roomy = rect.w > 700.0;
    if roomy {
        let (back, forward) = (PlayerAction::Skip(-10.0), PlayerAction::Skip(10.0));
        button(
            frame,
            line.take_left(40.0).center(36.0, 36.0),
            Icon::RotateCcw,
            text.back_10,
            back,
        );
        let place = line.take_left(40.0).center(36.0, 36.0);
        button(frame, place, Icon::RotateCw, text.forward_10, forward);
    }
    if app.has_next() {
        let place = line.take_left(40.0).center(36.0, 36.0);
        button(
            frame,
            place,
            Icon::SkipForward,
            text.next_episode,
            PlayerAction::Next,
        );
    }
    let volume = if player.state.muted {
        0.0
    } else {
        player.state.volume as f32
    };
    let (icon, tip) = match volume {
        0.0 => (Icon::VolumeX, text.unmute),
        v if v < 0.5 => (Icon::Volume1, text.mute),
        _ => (Icon::Volume2, text.mute),
    };
    let place = line.take_left(40.0).center(36.0, 36.0);
    button(frame, place, icon, tip, PlayerAction::ToggleMute);
    frame.slider(
        line.take_left(110.0).center(110.0, 20.0),
        volume,
        Slider::Volume,
        true,
    );
    line.take_left(10.0);

    let (icon, tip) = if app.window.is_fullscreen() {
        (Icon::Minimize, text.leave_fullscreen)
    } else {
        (Icon::Maximize, text.fullscreen)
    };
    let fullscreen = (icon, tip, Action::Player(PlayerAction::Fullscreen), false);
    let pop_out = (
        Icon::PictureInPicture,
        text.pop_out,
        Action::Player(PlayerAction::PopOut),
        false,
    );
    for (icon, tip, action, active) in [
        Some(fullscreen),
        maggi_pop_out::AVAILABLE.then_some(pop_out),
        Some((
            Icon::SlidersHorizontal,
            text.picture_settings,
            Action::Player(PlayerAction::TogglePanel),
            player.panel == Some(Panel::Picture),
        )),
        Some((
            Icon::UsersRound,
            text.together,
            Action::Player(PlayerAction::ToggleTogether),
            app.together.is_active() || player.panel == Some(Panel::Together),
        )),
    ]
    .into_iter()
    .flatten()
    {
        let place = line.take_right(40.0).center(36.0, 36.0);
        frame.icon_button(place, icon, tip, action, active);
    }
    if player.source.is_some() {
        for (icon, tip, menu) in [
            (Icon::Gauge, text.playback, Menu::Playback),
            (Icon::Captions, text.audio_and_subtitles, Menu::Tracks),
        ] {
            let place = line.take_right(40.0).center(36.0, 36.0);
            frame.icon_button(place, icon, tip, Action::OpenMenu(menu, place), false);
        }
    }

    let now = format::time(app.film_position());
    let width = frame.canvas.gfx.measure(&now, &TEXT, line.w).0;
    frame.canvas.label(&now, line, TEXT);
    let total = format!(" / {}", format::time(player.state.duration_seconds));
    line.take_left(width + 4.0);
    frame.canvas.label(&total, line, MUTED);
    line.take_left(frame.canvas.gfx.measure(&total, &MUTED, line.w).0 + 16.0);
    line.take_right(10.0);
    // Where there is no room, the picture panel shows it too.
    if let Some(size) = &player.state.picture {
        picture_size(frame, line, size);
    }
}

/// What the picture is calculated to, at the right end of `line` if it fits.
pub fn picture_size(frame: &mut Frame<'_>, mut line: Rect, size: &PictureSize) {
    let (short, long) = picture::size_texts(size, frame.text);
    let style = Style::new(12.0, theme::MUTED);
    let width = frame.canvas.gfx.measure(&short, &style, f32::MAX).0.ceil();
    if width <= line.w {
        let place = line.take_right(width);
        frame.canvas.label(&short, place, style);
        frame.explain(place, long);
    }
}

fn seek_bar(app: &App, player: &PlayerScreen, frame: &mut Frame<'_>, rect: Rect) {
    let duration = player.state.duration_seconds;
    let share = |seconds: f64| {
        if duration > 0.0 {
            (seconds / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    };
    let line = Rect::new(rect.x, rect.y + 8.0, rect.w, 4.0);
    let part = |value: f32| Rect {
        w: line.w * value,
        ..line
    };
    frame.canvas.fill_round(line, 2.0, theme::BORDER);
    let buffered = part(share(player.state.buffered_seconds));
    frame.canvas.fill_round(buffered, 2.0, theme::MUTED);
    let done = part(share(app.film_position()));
    frame.canvas.fill_round(done, 2.0, theme::ACCENT);
    if duration <= 0.0 {
        return;
    }
    let drag = Drag {
        slider: Slider::Seek,
        track: line,
        vertical: false,
    };
    let hovered = frame.hot(rect, Target::Drag(drag), None);
    if hovered || player.scrub.is_some() {
        frame
            .canvas
            .fill_circle((done.right(), line.y + 2.0), 7.0, theme::TEXT);
    }
    let shown = player.scrub.or_else(|| {
        let point = frame.pointer.filter(|_| hovered)?;
        Some(f64::from(drag.fraction(point)) * duration)
    });
    if let Some(seconds) = shown {
        let label = format::time(seconds);
        let width = 16.0 + 8.0 * label.len() as f32;
        let x =
            (line.x + line.w * share(seconds) - width / 2.0).clamp(line.x, line.right() - width);
        let place = Rect::new(x, line.y - 32.0, width, 22.0);
        frame.canvas.fill_round(place, 6.0, theme::SURFACE);
        frame.canvas.stroke_round(place, 6.0, 1.0, theme::BORDER);
        let style = Style::new(12.0, theme::TEXT).align(Align::Center);
        frame.canvas.label(&label, place, style);
    }
}

fn card(frame: &mut Frame<'_>, rect: Rect) {
    frame.canvas.fill_round(rect, 12.0, theme::SURFACE);
    frame.canvas.stroke_round(rect, 12.0, 1.0, theme::BORDER);
    frame.hot(rect, Target::Nothing, None);
}

fn center(app: &App, player: &PlayerScreen, frame: &mut Frame<'_>, rect: Rect) {
    if player.help_shown {
        return help(frame, rect);
    }
    match &player.phase {
        Phase::Failed(message) => {
            card(frame, rect);
            let text = frame.text;
            let mut place = rect.inset(24.0, 24.0);
            let title = TITLE.align(Align::Center);
            place.y += frame.canvas.text(text.playback_failed, place, title) + 6.0;
            let style = MUTED.align(Align::Center).lines(0);
            frame.canvas.text(message, place, style);
            let buttons = [
                (text.retry, ButtonKind::Primary, PlayerAction::Retry),
                (
                    text.close_player,
                    ButtonKind::Secondary,
                    PlayerAction::Leave,
                ),
            ];
            button_line(frame, rect, &buttons);
        }
        Phase::Ready if player.has_ended() && !continues(app) => {
            end_screen(app, player, frame, rect);
        }
        Phase::Ready if !is_loading(player) => {
            together::draw_waiting(frame, rect);
        }
        _ => {
            frame.canvas.fill_round(rect, 22.0, theme::OVERLAY);
            let style = TEXT.align(Align::Center);
            frame.canvas.label(frame.text.loading, rect, style);
        }
    }
}

fn is_loading(player: &PlayerScreen) -> bool {
    matches!(
        player.state.status,
        Status::Loading | Status::Buffering | Status::Ended
    )
}

/// Buttons side by side at the bottom of a card.
fn button_line(frame: &mut Frame<'_>, card: Rect, buttons: &[(&str, ButtonKind, PlayerAction)]) {
    let widths: Vec<f32> = buttons
        .iter()
        .map(|(label, ..)| frame.button_width(label, false))
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 8.0 * (buttons.len() as f32 - 1.0);
    let mut x = card.x + (card.w - total) / 2.0;
    let y = card.bottom() - 24.0 - CONTROL_HEIGHT;
    for ((label, kind, action), width) in buttons.iter().zip(widths) {
        frame.button((x, y), label, None, *kind, Action::Player(action.clone()));
        x += width + 8.0;
    }
}

fn end_screen(app: &App, player: &PlayerScreen, frame: &mut Frame<'_>, rect: Rect) {
    card(frame, rect);
    let text = frame.text;
    let Some(next) = player.next.as_ref().filter(|_| app.has_next()) else {
        let buttons = [
            (text.watch_again, ButtonKind::Primary, PlayerAction::Restart),
            (
                text.close_player,
                ButtonKind::Secondary,
                PlayerAction::Leave,
            ),
        ];
        return button_line(frame, rect, &buttons);
    };
    let picture = Rect::new(rect.x + 24.0, rect.y + 24.0, rect.w - 48.0, 186.0);
    let kinds = [ImageKind::Thumb, ImageKind::Backdrop, ImageKind::Poster];
    frame.picture(next, &kinds, picture, theme::RADIUS);
    let line = Rect::new(picture.x, picture.bottom() + 10.0, picture.w, 24.0);
    frame.canvas.text(&next.title, line, TITLE);
    let series = next.series_title.as_deref().unwrap_or_default();
    let note = format!(
        "{series} {}",
        format::episode_code(next, frame.text.episode_letter)
    );
    frame.canvas.text(&note, line.offset(0.0, 24.0), MUTED);
    match player.countdown {
        Some(seconds) => {
            let label = (text.next_episode_in)(seconds);
            let buttons = [
                (label.as_str(), ButtonKind::Primary, PlayerAction::Next),
                (
                    text.cancel,
                    ButtonKind::Secondary,
                    PlayerAction::CancelCountdown,
                ),
            ];
            button_line(frame, rect, &buttons);
        }
        None => {
            let buttons = [
                (text.next_episode, ButtonKind::Primary, PlayerAction::Next),
                (
                    text.watch_again,
                    ButtonKind::Secondary,
                    PlayerAction::Restart,
                ),
                (text.close, ButtonKind::Secondary, PlayerAction::Leave),
            ];
            button_line(frame, rect, &buttons);
        }
    }
}

fn help(frame: &mut Frame<'_>, rect: Rect) {
    card(frame, rect);
    let text = frame.text;
    let mut place = rect.inset(24.0, 20.0);
    let mut heading = place.take_top(36.0);
    let close = heading.take_right(28.0).center(28.0, 28.0);
    let toggle = Action::Player(PlayerAction::ToggleHelp);
    frame.icon_button(close, Icon::X, text.close, toggle, false);
    frame.canvas.label(text.shortcuts, heading, TITLE);
    for ((shortcut, key), label) in shortcuts::ALL.iter().zip(text.shortcut_labels) {
        let line = place.take_top(26.0);
        let keys = if *shortcut == Shortcut::Play {
            format!("{} / {key}", text.space_key)
        } else {
            (*key).to_owned()
        };
        frame.canvas.label(label, line, TEXT);
        frame.canvas.label(&keys, line, MUTED.align(Align::Right));
    }
}

fn panel(app: &App, frame: &mut Frame<'_>, rect: Rect) {
    let text = frame.text;
    let together = app
        .player
        .as_ref()
        .is_some_and(|player| player.panel == Some(Panel::Together));
    frame.canvas.fill(rect, theme::BG);
    let edge = Rect { w: 1.0, ..rect };
    frame.canvas.fill(edge, theme::LINE);
    frame.hot(rect, Target::Nothing, None);

    let mut rest = rect;
    let header = rest.take_top(TITLE_BAR);
    frame.scrolled(ScrollId::Panel, rest, |frame, content| {
        let content = content.inset(20.0, 0.0);
        let mut place = content.offset(0.0, 16.0);
        if together {
            return together::content(app, frame, place) + 40.0;
        }
        let label = Style::new(14.0, theme::TEXT).weight(Weight::Medium);
        place.y += frame.canvas.text(text.preset, place, label) + 6.0;
        let button = Rect {
            h: CONTROL_HEIGHT,
            ..place
        };
        let name = app.settings().picture.name(text);
        frame.select(button, &name, Action::OpenMenu(Menu::Presets, button));
        place.y += CONTROL_HEIGHT + 8.0;

        let custom = app.settings().picture.values.engine == Engine::Custom;
        let comparing = app.player.as_ref().is_some_and(|player| player.comparing);
        let kind = if comparing && custom {
            ButtonKind::Active
        } else {
            ButtonKind::Secondary
        };
        let half = Rect {
            w: (place.w - 8.0) / 2.0,
            ..button
        }
        .offset(0.0, CONTROL_HEIGHT + 8.0);
        let compare = Action::Player(PlayerAction::ToggleCompare);
        frame.button_in(half, text.compare, None, kind, Some(compare));
        frame.button_in(
            half.offset(half.w + 8.0, 0.0),
            text.reset_picture,
            None,
            ButtonKind::Secondary,
            Some(Action::ResetPicture),
        );
        place.y += CONTROL_HEIGHT + 24.0;
        place.y += picture_controls(app, frame, place) + 24.0;
        place.y - content.y
    });

    frame.canvas.fill(
        Rect {
            x: rect.x + 1.0,
            ..header
        },
        theme::BG,
    );
    frame.hot(header, Target::Caption, None);
    let line = Rect::new(header.x, header.bottom() - 1.0, header.w, 1.0);
    frame.canvas.fill(line, theme::LINE);
    let mut inner = header.inset(12.0, 10.0);
    let (title, toggle) = if together {
        (text.together, PlayerAction::ToggleTogether)
    } else {
        (text.picture_settings, PlayerAction::TogglePanel)
    };
    let toggle = Action::Player(toggle);
    let close = inner.take_left(36.0);
    frame.icon_button(close, Icon::ChevronRight, text.close, toggle, false);
    inner.x += 6.0;
    inner.w = (inner.w - WINDOW_BUTTONS).max(0.0);
    frame.canvas.label(title, inner, TITLE);
    window_buttons(app, frame, header);
}

fn divider(app: &App, frame: &mut Frame<'_>, rect: Rect) {
    let text = frame.text;
    let middle = rect.x + rect.w / 2.0;
    let grip = Rect::new(middle - 20.0, rect.y, 40.0, rect.h);
    let drag = Drag {
        slider: Slider::Split,
        track: app.picture_rect(),
        vertical: false,
    };
    frame.hot(grip, Target::Drag(drag), None);
    frame
        .canvas
        .fill(Rect::new(middle - 1.0, rect.y, 2.0, rect.h), theme::TEXT);
    let handle = rect.center(36.0, 36.0);
    frame.canvas.fill_round(handle, 18.0, theme::SURFACE);
    frame.canvas.stroke_round(handle, 18.0, 1.0, theme::BORDER);
    frame.canvas.icon(
        Icon::ChevronsLeftRight,
        handle.center(16.0, 16.0),
        theme::TEXT,
        false,
    );
    let style = Style::new(12.0, theme::TEXT);
    for (label, right) in [(text.original, false), (text.enhanced, true)] {
        let width = frame.canvas.gfx.measure(label, &style, f32::MAX).0 + 16.0;
        let x = if right {
            middle + 12.0
        } else {
            middle - 12.0 - width
        };
        let place = Rect::new(x, handle.bottom() + 10.0, width, 24.0);
        frame.canvas.fill_round(place, 6.0, theme::OVERLAY);
        frame.canvas.label(label, place, style.align(Align::Center));
    }
}

fn stats(player: &PlayerScreen, frame: &mut Frame<'_>, rect: Rect) {
    let Some(stats) = &player.stats else { return };
    let text = frame.text;
    frame.canvas.fill_round(rect, theme::RADIUS, theme::OVERLAY);
    let mut place = rect.inset(14.0, 12.0);
    let time = stats.frame_time_ms.map_or_else(
        || "–".to_owned(),
        |time| format!("{} ms", format::number(time, 1, text.decimal_separator)),
    );
    let values = [
        format!("{} × {}", stats.source_width, stats.source_height),
        format!("{} × {}", stats.output_width, stats.output_height),
        format!("{} / {}", stats.dropped_frames, stats.total_frames),
        time,
    ];
    for (label, value) in text.stat_labels.iter().zip(values) {
        let line = place.take_top(23.0);
        frame
            .canvas
            .label(label, line, Style::new(13.0, theme::MUTED));
        let style = Style::new(13.0, theme::TEXT).align(Align::Right);
        frame.canvas.label(&value, line, style);
    }
}
