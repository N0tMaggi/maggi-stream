//! Watching together: the groups of the server, or the one this app is in. The page and the
//! panel of the player show the same.

use maggi_together::{Group, GroupState};

use super::media::NOTE;
use crate::app::browse::Load;
use crate::app::{Action, App, Busy, GroupAction, people};
use crate::gfx::{Icon, Rect, Style, Weight};
use crate::player::{Panel, view};
use crate::text::{Text, together_problem};
use crate::ui::{ButtonKind, CONTROL_HEIGHT, Frame, theme};

const MAX_WIDTH: f32 = 720.0;
const HEADING: Style = Style::new(16.0, theme::TEXT).weight(Weight::Semibold);
const LABEL: Style = Style::new(14.0, theme::TEXT).weight(Weight::Medium);
const TEXT: Style = Style::new(14.0, theme::TEXT);
const SMALL: Style = Style::new(13.0, theme::MUTED);
const ERROR: Style = Style::new(13.0, theme::DANGER_TEXT).lines(0);
const HINT: Style = Style::new(14.0, theme::TEXT).lines(0);
const ROW: f32 = 64.0;

pub fn draw(app: &App, frame: &mut Frame<'_>, at: Rect) -> f32 {
    let width = at.w.min(MAX_WIDTH);
    let mut place = Rect::new((at.x + (at.w - width) / 2.0).round(), at.y, width, 0.0);
    let title = Style::new(24.0, theme::TEXT).weight(Weight::Semibold);
    place.y += frame.canvas.text(frame.text.together, place, title) + 12.0;
    place.y += content(app, frame, place);
    place.y - at.y
}

/// Everything below the title. Returns its height.
pub fn content(app: &App, frame: &mut Frame<'_>, at: Rect) -> f32 {
    match &app.together.status.group {
        Some(group) => inside(app, group, frame, at),
        None => outside(app, frame, at),
    }
}

fn card(frame: &Frame<'_>, rect: Rect) {
    frame.canvas.fill_round(rect, 12.0, theme::SURFACE);
    frame.canvas.stroke_round(rect, 12.0, 1.0, theme::LINE);
}

fn outside(app: &App, frame: &mut Frame<'_>, at: Rect) -> f32 {
    let text = frame.text;
    let company = &app.together;
    let mut place = at;
    place.y += frame.canvas.text(text.together_hint, place, SMALL.lines(0));
    place.y += 16.0;

    let free = company.busy.is_none();
    let label = if company.busy == Some(Busy::Creating) {
        text.together_creating
    } else {
        text.together_create
    };
    let width = frame.button_width(label, true);
    let button = Rect::new(place.x, place.y, width, CONTROL_HEIGHT);
    let create = free.then_some(Action::Group(GroupAction::Create));
    let icon = Some(Icon::UsersRound);
    frame.button_in(button, label, icon, ButtonKind::Primary, create);
    let name = Rect::new(
        button.right() + 14.0,
        place.y,
        (place.right() - button.right() - 14.0).max(0.0),
        CONTROL_HEIGHT,
    );
    frame.canvas.label(&app.default_group_name(), name, SMALL);
    place.y += CONTROL_HEIGHT;
    if let Some(problem) = company.problem {
        place.y += 10.0;
        place.y += frame
            .canvas
            .text(together_problem(text, problem), place, ERROR);
    }

    place.y += 24.0;
    let mut heading = Rect { h: 36.0, ..place };
    let refresh = heading.take_right(36.0);
    let again = Action::Group(GroupAction::Refresh);
    frame.icon_button(refresh, Icon::RotateCw, text.together_refresh, again, false);
    frame.canvas.label(text.together_groups, heading, HEADING);
    place.y += 44.0;
    match &company.groups {
        Load::Pending => place.y += frame.canvas.text(text.loading, place, SMALL),
        Load::Failed(message) => place.y += frame.canvas.text(message, place, ERROR),
        Load::Ready(groups) if groups.is_empty() => {
            place.y += frame.canvas.text(text.together_none, place, SMALL.lines(0));
        }
        Load::Ready(groups) => {
            let all = Rect {
                h: ROW * groups.len() as f32,
                ..place
            };
            card(frame, all);
            for (index, group) in groups.iter().enumerate() {
                let row = Rect { h: ROW, ..place };
                if index > 0 {
                    frame.canvas.fill(Rect { h: 1.0, ..row }, theme::LINE);
                }
                group_row(app, group, frame, row);
                place.y += ROW;
            }
        }
    }
    place.y - at.y
}

fn group_row(app: &App, group: &Group, frame: &mut Frame<'_>, row: Rect) {
    let text = frame.text;
    let busy = app.together.busy.as_ref();
    let joining = matches!(busy, Some(Busy::Joining(id)) if *id == group.id);
    let label = if joining {
        text.together_joining
    } else {
        text.together_join
    };
    let mut line = row.inset(16.0, 11.0);
    let width = frame.button_width(label, false);
    let button = line.take_right(width).center(width, CONTROL_HEIGHT);
    let join = Action::Group(GroupAction::Join(group.id.clone()));
    let action = busy.is_none().then_some(join);
    frame.button_in(button, label, None, ButtonKind::Secondary, action);
    line.w -= 16.0;
    frame.canvas.text(&group.name, line, LABEL);
    let names = names(&group.participants, text).join(", ");
    frame.canvas.text(&names, line.offset(0.0, 22.0), NOTE);
}

fn names(participants: &[String], text: &Text) -> Vec<String> {
    let name = |(name, devices): (&str, u32)| match devices {
        1 => name.to_owned(),
        devices => (text.together_devices)(name, devices),
    };
    people(participants).into_iter().map(name).collect()
}

fn state(app: &App, text: &'static Text) -> &'static str {
    let status = &app.together.status;
    match status.state {
        _ if !status.connected => text.together_lost,
        _ if app.together.can_follow() => text.together_without_you,
        GroupState::Idle => text.together_idle,
        GroupState::Waiting => text.together_waiting,
        GroupState::Paused => text.together_paused,
        GroupState::Playing => text.together_playing,
    }
}

fn inside(app: &App, group: &Group, frame: &mut Frame<'_>, at: Rect) -> f32 {
    let text = frame.text;
    let company = &app.together;
    let state = state(app, text);
    let note = SMALL.lines(0);
    let room = at.w - 32.0;
    let mut buttons = Vec::new();
    if company.can_follow() {
        buttons.push((
            text.together_follow,
            ButtonKind::Primary,
            GroupAction::Follow,
        ));
    } else if company.waiting {
        buttons.push((text.together_start, ButtonKind::Primary, GroupAction::Start));
    }
    buttons.push((
        text.together_leave,
        ButtonKind::Secondary,
        GroupAction::Leave,
    ));
    // One below the other where they do not fit side by side.
    let widths = buttons
        .iter()
        .map(|(label, ..)| frame.button_width(label, false));
    let beside = widths.sum::<f32>() + 8.0 * (buttons.len() as f32 - 1.0) <= room;
    let lines = if beside { 1.0 } else { buttons.len() as f32 };
    let state_height = frame.canvas.gfx.measure(state, &note, room).1;
    let top = Rect {
        h: 16.0 + 26.0 + state_height + 16.0 + lines * (CONTROL_HEIGHT + 8.0) + 8.0,
        ..at
    };
    card(frame, top);
    let mut place = top.inset(16.0, 16.0);
    frame.canvas.text(&group.name, place, HEADING);
    place.take_top(26.0);
    frame.canvas.text(state, place, note);
    place.take_top(state_height + 16.0);
    let (mut x, mut y) = (place.x, place.y);
    for (label, kind, action) in buttons {
        let width = frame.button((x, y), label, None, kind, Action::Group(action));
        if beside {
            x += width + 8.0;
        } else {
            y += CONTROL_HEIGHT + 8.0;
        }
    }

    let mut place = Rect {
        y: top.bottom() + 24.0,
        h: 24.0,
        ..at
    };
    frame.canvas.label(text.together_people, place, HEADING);
    place.y += 32.0;
    for name in names(&group.participants, text) {
        let line = Rect { h: 32.0, ..place };
        let icon = Rect::new(line.x + 2.0, line.y + 8.0, 16.0, 16.0);
        frame
            .canvas
            .icon(Icon::UserRound, icon, theme::MUTED, false);
        let name_place = Rect::new(line.x + 30.0, line.y, line.w - 30.0, line.h);
        frame.canvas.label(&name, name_place, TEXT);
        place.y += 32.0;
    }
    place.y - at.y
}

/// The short message, or what is wrong with the group while a film fills the window.
fn hint(app: &App) -> Option<&str> {
    let company = &app.together;
    let lost = company.is_active() && !company.status.connected && app.film_here().is_some();
    let lost = lost.then_some(app.text.together_lost);
    company.hint.as_deref().or(lost)
}

pub fn hint_rect(app: &App) -> Option<Rect> {
    let hint = hint(app)?;
    let window = app.full();
    let film = app.film_here();
    // The panel keeps its place.
    let covered = film
        .and_then(|player| player.panel)
        .map_or(0.0, |_: Panel| view::PANEL.min(window.w));
    let room = if window.w - covered < 240.0 {
        window.w
    } else {
        window.w - covered
    };
    let (width, height) = app.measure(hint, &HINT, (room - 64.0).min(480.0));
    let (width, height) = (width.ceil() + 33.0, height + 20.0);
    let y = if film.is_some() {
        super::TITLE_BAR + 16.0
    } else {
        window.h - height - 24.0
    };
    Some(Rect::new(((room - width) / 2.0).round(), y, width, height))
}

pub fn draw_hint(app: &App, frame: &mut Frame<'_>, rect: Rect) {
    if let Some(hint) = hint(app) {
        frame.canvas.fill_round(rect, theme::RADIUS, theme::SURFACE);
        frame
            .canvas
            .stroke_round(rect, theme::RADIUS, 1.0, theme::BORDER);
        frame.canvas.text(hint, rect.inset(16.0, 10.0), HINT);
    }
}

/// Size of the message that the group waits for somebody, with its button.
pub fn waiting_size(app: &App) -> (f32, f32) {
    let label = app.measure(app.text.together_waiting, &TEXT, f32::MAX).0;
    let button = app
        .measure(app.text.together_start, &crate::ui::LABEL, f32::MAX)
        .0
        + 30.0;
    (label.ceil() + button.ceil() + 42.0, 52.0)
}

pub fn draw_waiting(frame: &mut Frame<'_>, rect: Rect) {
    let text = frame.text;
    frame.canvas.fill_round(rect, 12.0, theme::OVERLAY);
    let mut line = rect.inset(8.0, 8.0);
    let button = line.take_right(frame.button_width(text.together_start, false));
    let start = Some(Action::Group(GroupAction::Start));
    let kind = ButtonKind::Secondary;
    frame.button_in(button, text.together_start, None, kind, start);
    line.x += 10.0;
    frame.canvas.label(text.together_waiting, line, TEXT);
}
