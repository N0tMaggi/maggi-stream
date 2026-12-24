//! All picture settings with their explanations, for the settings page and the
//! panel of the player.

use maggi_mpv::enhance::{Control, ControlKind, controls};
use serde_json::Value;

use crate::app::{Action, App, Slider};
use crate::gfx::{Align, Icon, Rect, Style, Weight};
use crate::menu::Menu;
use crate::picture;
use crate::player::view::picture_size;
use crate::text::ControlText;
use crate::ui::{CONTROL_HEIGHT, Frame, theme};

const LABEL: Style = Style::new(14.0, theme::TEXT).weight(Weight::Medium);
const DESCRIPTION: Style = Style::new(13.0, theme::MUTED).lines(0);
const HELP: Style = Style::new(13.0, theme::TEXT).lines(0);
const PADDING: f32 = 16.0;

/// Draws one card per group below each other, or in two columns where `at` is
/// wide enough. Returns the height.
pub fn picture_controls(app: &App, frame: &mut Frame<'_>, at: Rect) -> f32 {
    let two = at.w > 860.0;
    let width = if two { (at.w - 24.0) / 2.0 } else { at.w };
    let mut columns = [at.y, at.y];
    for (index, group) in frame.text.picture.groups.iter().enumerate() {
        // Keeps the reading order: the first groups stay on the left.
        let column = usize::from(two && index >= 4);
        let place = Rect::new(
            at.x + column as f32 * (width + 24.0),
            columns[column],
            width,
            0.0,
        );
        let height = draw_group(app, frame, group.id, group.label, group.help, place);
        columns[column] += height + 24.0;
    }
    columns[0].max(columns[1]) - at.y - 24.0
}

fn draw_group(
    app: &App,
    frame: &mut Frame<'_>,
    id: &str,
    label: &str,
    help: &str,
    at: Rect,
) -> f32 {
    let text = frame.text;
    let settings = &app.settings().picture.values;
    let can = app.capabilities();
    let values = picture::values(settings);
    let shared = picture::group_problem(id, settings, can, text);

    let mut place = at;
    let heading = Style::new(16.0, theme::TEXT).weight(Weight::Semibold);
    let height = frame.canvas.text(label, place, heading);
    let size = app.player.as_ref().and_then(|player| player.state.picture);
    if let Some(size) = size.filter(|_| id == "scaling") {
        let mut line = Rect { h: height, ..place };
        line.take_left(frame.canvas.gfx.measure(label, &heading, line.w).0 + 12.0);
        picture_size(frame, line, &size);
    }
    place.y += height + 2.0;
    place.y += frame.canvas.text(help, place, DESCRIPTION);
    if let Some(problem) = shared {
        place.y += 2.0;
        let style = Style {
            color: theme::ACCENT,
            ..DESCRIPTION
        };
        place.y += frame.canvas.text(problem, place, style);
    }
    place.y += 10.0;

    let members = || {
        controls()
            .iter()
            .filter(|control| control.group == id)
            .filter_map(|control| Some((control, text.picture.control(control.key)?)))
    };
    let row = |control: &'static Control, words: &'static ControlText| Row {
        control,
        words,
        value: &values[control.key],
        problem: picture::problem(control.key, settings, can, text),
        show_problem: shared.is_none(),
        explained: app.explained == Some(control.key),
    };
    let height: f32 = members().map(|(c, w)| row(c, w).height(frame, at.w)).sum();
    let card = Rect { h: height, ..place };
    frame.canvas.fill_round(card, 12.0, theme::SURFACE);
    frame.canvas.stroke_round(card, 12.0, 1.0, theme::LINE);
    let mut y = card.y;
    for (index, (control, words)) in members().enumerate() {
        if index > 0 {
            frame
                .canvas
                .fill(Rect::new(card.x, y, card.w, 1.0), theme::LINE);
        }
        let row = row(control, words);
        let place = Rect::new(card.x, y, card.w, row.height(frame, at.w));
        row.draw(frame, place);
        y = place.bottom();
    }
    y - at.y
}

struct Row<'a> {
    control: &'static Control,
    words: &'static ControlText,
    value: &'a Value,
    problem: Option<&'static str>,
    /// Not when the whole group already says it.
    show_problem: bool,
    explained: bool,
}

impl Row<'_> {
    fn notes(&self) -> Vec<(String, Style)> {
        let mut notes = vec![(self.words.description.to_owned(), DESCRIPTION)];
        if let Some(problem) = self.problem.filter(|_| self.show_problem) {
            let color = theme::ACCENT;
            notes.push((
                problem.to_owned(),
                Style {
                    color,
                    ..DESCRIPTION
                },
            ));
        }
        if self.explained {
            notes.push((self.words.help.to_owned(), HELP));
            for option in self.words.options {
                notes.push((format!("{}: {}", option.label, option.help), HELP));
            }
        }
        notes
    }

    fn height(&self, frame: &Frame<'_>, width: f32) -> f32 {
        let width = width - 2.0 * PADDING;
        let notes: f32 = self
            .notes()
            .iter()
            .map(|(note, style)| frame.canvas.gfx.measure(note, style, width).1 + 4.0)
            .sum();
        let input = match self.control.kind {
            ControlKind::Toggle => 0.0,
            ControlKind::Range { .. } => 28.0,
            ControlKind::Select { .. } => CONTROL_HEIGHT + 8.0,
        };
        12.0 + 24.0 + notes + input + 10.0
    }

    fn draw(&self, frame: &mut Frame<'_>, row: Rect) {
        // Rows out of sight only take up space.
        if frame.visible(row).is_empty() {
            return;
        }
        let text = frame.text;
        let key = self.control.key;
        let enabled = self.problem.is_none();
        let mut place = row.inset(PADDING, 12.0);
        let mut line = place.take_top(24.0);
        let label_width = frame.canvas.gfx.measure(self.words.label, &LABEL, line.w).0;
        frame.canvas.label(self.words.label, line, LABEL);
        let info = Rect::new(line.x + label_width + 4.0, line.y, 24.0, 24.0);
        frame.info_button(info, text.explain, Action::Explain(key), self.explained);

        if self.control.kind == ControlKind::Toggle {
            let on = self.value.as_bool().unwrap_or_default();
            let action = Action::SetControl(key, Value::from(!on));
            let place = line.take_right(40.0).center(40.0, 22.0);
            frame.switch(place, on, enabled.then_some(action));
        } else if matches!(self.control.kind, ControlKind::Range { .. }) {
            let value = picture::display(self.control, self.value, text);
            let color = if enabled { theme::TEXT } else { theme::MUTED };
            let style = Style::new(14.0, color).align(Align::Right);
            frame.canvas.label(&value, line, style);
        }
        for (note, style) in self.notes() {
            let height = frame.canvas.text(&note, place, style);
            place.take_top(height + 4.0);
        }
        match self.control.kind {
            ControlKind::Range { min, max, .. } => {
                let value = self.value.as_f64().unwrap_or(min);
                let fraction = ((value - min) / (max - min)) as f32;
                let track = Rect::new(place.x - 7.0, place.y + 4.0, place.w + 14.0, 20.0);
                frame.slider(track, fraction, Slider::Control(key), enabled);
            }
            ControlKind::Select { .. } => {
                let button = Rect::new(place.x, place.y + 4.0, place.w, CONTROL_HEIGHT);
                let value = picture::display(self.control, self.value, text);
                if enabled {
                    let action = Action::OpenMenu(Menu::Control(key), button);
                    frame.select(button, &value, action);
                } else {
                    let color = theme::MUTED.with_alpha(0.6);
                    frame
                        .canvas
                        .stroke_round(button, theme::RADIUS, 1.0, theme::LINE);
                    let style = Style::new(14.0, color);
                    frame.canvas.label(&value, button.inset(12.0, 0.0), style);
                }
            }
            ControlKind::Toggle => {}
        }
    }
}

impl Frame<'_> {
    fn info_button(&mut self, rect: Rect, tip: &'static str, action: Action, open: bool) {
        let hovered = self.hot(rect, crate::ui::Target::Click(action), Some(tip));
        let color = match (open, hovered) {
            (true, _) => theme::ACCENT,
            (false, true) => theme::TEXT,
            (false, false) => theme::MUTED,
        };
        if self.focused() {
            self.canvas.stroke_round(rect, 12.0, 2.0, theme::ACCENT);
        }
        self.canvas
            .icon(Icon::Info, rect.center(15.0, 15.0), color, false);
    }
}
