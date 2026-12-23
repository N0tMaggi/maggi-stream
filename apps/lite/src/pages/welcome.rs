//! Server address, then user name and password.

use super::{TITLE_BAR, window_buttons};
use crate::app::{Action, App};
use crate::gfx::{Align, Rect, Style, Weight};
use crate::ui::{ButtonKind, Field, Frame, Target, theme};

const WIDTH: f32 = 384.0;
const FIELD_LABEL: Style = Style::new(14.0, theme::TEXT).weight(Weight::Medium);

pub fn draw(app: &App, frame: &mut Frame<'_>, window: Rect) {
    let bar = Rect {
        h: TITLE_BAR,
        ..window
    };
    frame.hot(bar, Target::Caption, None);
    window_buttons(app, frame, bar);

    let text = frame.text;
    let server = app.session.client();
    let welcome = &app.welcome;
    let error_style = Style::new(13.0, theme::DANGER_TEXT).lines(0);
    let error_height = welcome.error.as_ref().map_or(0.0, |error| {
        app.measure(error, &error_style, WIDTH - 48.0).1 + 12.0
    });
    let card_height = 48.0 + error_height + if server.is_some() { 236.0 } else { 118.0 };
    let total = 180.0 + card_height;
    let mut y = ((window.h - total) / 2.0).max(TITLE_BAR).round();
    let x = ((window.w - WIDTH) / 2.0).round();

    app.draw_logo(frame, Rect::new(x + (WIDTH - 80.0) / 2.0, y, 80.0, 80.0));
    y += 92.0;
    let line = Rect::new(x, y, WIDTH, 34.0);
    let title = Style::new(24.0, theme::TEXT)
        .weight(Weight::Semibold)
        .align(Align::Center);
    frame.canvas.text(crate::NAME, line, title);
    let hint = match server {
        Some(client) if app.server_name.is_empty() => (text.sign_in_hint)(client.server()),
        Some(_) => (text.sign_in_hint)(&app.server_name),
        None => text.connect_hint.to_owned(),
    };
    let hint_style = Style::new(14.0, theme::MUTED).align(Align::Center);
    frame.canvas.text(&hint, line.offset(0.0, 38.0), hint_style);
    y += 88.0;

    let card = Rect::new(x, y, WIDTH, card_height);
    frame.canvas.fill_round(card, 12.0, theme::SURFACE);
    frame.canvas.stroke_round(card, 12.0, 1.0, theme::LINE);
    let mut place = card.inset(24.0, 24.0);
    let mut field = |frame: &mut Frame<'_>, label: &str, field: Field| {
        frame.canvas.text(label, place, FIELD_LABEL);
        frame.field(field, Rect::new(place.x, place.y + 26.0, place.w, 40.0));
        place.take_top(82.0);
    };
    if server.is_some() {
        field(frame, text.username, Field::Username);
        field(frame, text.password, Field::Password);
    } else {
        field(frame, text.server_address, Field::Address);
    }
    if let Some(error) = &welcome.error {
        place.take_top(-4.0);
        frame.canvas.text(error, place, error_style);
        place.take_top(error_height + 4.0);
    }
    let button = Rect { h: 40.0, ..place };
    let (label, action) = match (server.is_some(), welcome.busy) {
        (true, false) => (text.sign_in, Some(Action::SignIn)),
        (true, true) => (text.signing_in, None),
        (false, true) => (text.connecting, None),
        (false, false) if welcome.warned.is_some() => (text.connect_anyway, Some(Action::Connect)),
        (false, false) => (text.connect, Some(Action::Connect)),
    };
    frame.button_in(button, label, None, ButtonKind::Primary, action);
    if server.is_some() {
        let link = Rect::new(button.x, button.bottom() + 12.0, button.w, 24.0);
        let hovered = frame.click(link, Action::ChangeServer);
        let color = if hovered { theme::TEXT } else { theme::MUTED };
        let style = Style::new(13.0, color).align(Align::Center);
        frame.canvas.label(text.other_server, link, style);
    }
}
