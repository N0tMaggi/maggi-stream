use crate::app::{Action, Slider};
use crate::gfx::{Align, Color, Icon, Rect, Style, Weight};

use super::frame::{Drag, Frame, Target};
use super::theme;
use super::window::Field;

pub const CONTROL_HEIGHT: f32 = 36.0;
pub const LABEL: Style = Style::new(14.0, theme::TEXT).weight(Weight::Medium);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    /// Secondary that is switched on.
    Active,
}

impl Frame<'_> {
    fn focus_ring(&self, rect: Rect, radius: f32) {
        if self.focused() {
            self.canvas
                .stroke_round(rect.inset(-3.0, -3.0), radius + 3.0, 2.0, theme::ACCENT);
        }
    }

    pub fn button_width(&self, label: &str, icon: bool) -> f32 {
        let (width, _) = self.canvas.gfx.measure(label, &LABEL, f32::MAX);
        width + 30.0 + if icon { 24.0 } else { 0.0 }
    }

    /// Draws a button at the top left of `at` and returns its width.
    pub fn button(
        &mut self,
        at: (f32, f32),
        label: &str,
        icon: Option<Icon>,
        kind: ButtonKind,
        action: Action,
    ) -> f32 {
        let width = self.button_width(label, icon.is_some());
        let rect = Rect::new(at.0, at.1, width, CONTROL_HEIGHT);
        self.button_in(rect, label, icon, kind, Some(action));
        width
    }

    /// `None` as the action disables the button.
    pub fn button_in(
        &mut self,
        rect: Rect,
        label: &str,
        icon: Option<Icon>,
        kind: ButtonKind,
        action: Option<Action>,
    ) {
        let enabled = action.is_some();
        let hovered = action.is_some_and(|action| self.click(rect, action));
        let fade = |color: Color| {
            if enabled {
                color
            } else {
                color.with_alpha(0.5)
            }
        };
        let color = match kind {
            ButtonKind::Primary => {
                let fill = if hovered {
                    theme::ACCENT_HOVER
                } else {
                    theme::ACCENT
                };
                self.canvas.fill_round(rect, theme::RADIUS, fade(fill));
                theme::ON_ACCENT
            }
            ButtonKind::Secondary | ButtonKind::Active => {
                let fill = if hovered {
                    theme::RAISED
                } else {
                    theme::SURFACE
                };
                let active = kind == ButtonKind::Active;
                let line = if active { theme::ACCENT } else { theme::BORDER };
                self.canvas.fill_round(rect, theme::RADIUS, fill);
                self.canvas
                    .stroke_round(rect, theme::RADIUS, 1.0, fade(line));
                fade(if active { theme::ACCENT } else { theme::TEXT })
            }
        };
        let (label_width, _) = self.canvas.gfx.measure(label, &LABEL, f32::MAX);
        let content = label_width + if icon.is_some() { 24.0 } else { 0.0 };
        let mut inner = rect.center(content.min(rect.w - 16.0), rect.h);
        if let Some(icon) = icon {
            let filled = matches!(icon, Icon::Play | Icon::Pause)
                || (icon == Icon::Heart && kind == ButtonKind::Active);
            let place = inner.take_left(24.0);
            self.canvas.icon(
                icon,
                Rect::new(place.x, place.y + (place.h - 16.0) / 2.0, 16.0, 16.0),
                color,
                filled,
            );
        }
        self.canvas.label(label, inner, Style { color, ..LABEL });
        if enabled {
            self.focus_ring(rect, theme::RADIUS);
        }
    }

    pub fn icon_button(
        &mut self,
        rect: Rect,
        icon: Icon,
        tip: &'static str,
        action: Action,
        active: bool,
    ) {
        let hovered = self.hot(rect, Target::Click(action), Some(tip));
        if hovered {
            self.canvas.fill_round(rect, theme::RADIUS, theme::RAISED);
        }
        let color = if active { theme::ACCENT } else { theme::TEXT };
        let filled = matches!(icon, Icon::Play | Icon::Pause);
        self.canvas
            .icon(icon, rect.center(18.0, 18.0), color, filled);
        self.focus_ring(rect, theme::RADIUS);
    }

    /// Shows the current choice and opens a menu below.
    pub fn select(&mut self, rect: Rect, value: &str, action: Action) {
        let hovered = self.click(rect, action);
        let fill = if hovered { theme::RAISED } else { theme::BG };
        self.canvas.fill_round(rect, theme::RADIUS, fill);
        self.canvas
            .stroke_round(rect, theme::RADIUS, 1.0, theme::BORDER);
        self.focus_ring(rect, theme::RADIUS);
        let mut inner = rect.inset(12.0, 0.0);
        let arrow = inner.take_right(16.0);
        self.canvas.icon(
            Icon::ChevronDown,
            arrow.center(16.0, 16.0),
            theme::MUTED,
            false,
        );
        inner.w -= 6.0;
        self.canvas
            .label(value, inner, Style::new(14.0, theme::TEXT));
    }

    pub fn select_width(&self, value: &str) -> f32 {
        let style = Style::new(14.0, theme::TEXT);
        self.canvas.gfx.measure(value, &style, f32::MAX).0 + 48.0
    }

    pub fn switch(&mut self, rect: Rect, on: bool, action: Option<Action>) {
        let enabled = action.is_some();
        if let Some(action) = action {
            self.click(rect, action);
            self.focus_ring(rect, rect.h / 2.0);
        }
        let fade = |color: Color| {
            if enabled {
                color
            } else {
                color.with_alpha(0.4)
            }
        };
        let (track, knob) = if on {
            (theme::ACCENT, theme::ON_ACCENT)
        } else {
            (theme::BORDER, theme::TEXT)
        };
        let radius = rect.h / 2.0;
        self.canvas.fill_round(rect, radius, fade(track));
        let x = if on {
            rect.right() - radius
        } else {
            rect.x + radius
        };
        self.canvas
            .fill_circle((x, rect.y + radius), radius - 3.0, fade(knob));
    }

    /// `value` from 0 to 1.
    pub fn slider(&mut self, rect: Rect, value: f32, slider: Slider, enabled: bool) {
        let track = rect.inset(7.0, 0.0);
        if enabled {
            let drag = Drag {
                slider,
                track,
                vertical: false,
            };
            self.hot(rect, Target::Drag(drag), None);
            self.focus_ring(rect.inset(0.0, 2.0), 4.0);
        }
        let color = theme::TEXT.with_alpha(if enabled { 1.0 } else { 0.4 });
        let line = Rect::new(track.x, rect.y + rect.h / 2.0 - 2.0, track.w, 4.0);
        let fill = track.w * value.clamp(0.0, 1.0);
        self.canvas.fill_round(line, 2.0, theme::BORDER);
        self.canvas.fill_round(Rect { w: fill, ..line }, 2.0, color);
        self.canvas
            .fill_circle((track.x + fill, line.y + 2.0), 7.0, color);
    }

    /// How much of a title has been watched.
    pub fn progress(&self, rect: Rect, value: f32) {
        self.canvas.fill_round(rect, rect.h / 2.0, theme::BORDER);
        let done = Rect {
            w: (rect.w * value.clamp(0.0, 1.0)).max(rect.h),
            ..rect
        };
        self.canvas.fill_round(done, rect.h / 2.0, theme::ACCENT);
    }

    /// The frame of a text field. The text is drawn by `Fields`.
    pub fn field(&mut self, field: Field, rect: Rect) {
        self.canvas.fill_round(rect, theme::RADIUS, theme::BG);
        self.canvas
            .stroke_round(rect, theme::RADIUS, 1.0, theme::BORDER);
        self.click(rect, Action::FocusField(field));
        let left = if field == Field::Search {
            let icon = Rect::new(rect.x + 12.0, rect.y, 16.0, rect.h).center(16.0, 16.0);
            self.canvas.icon(Icon::Search, icon, theme::MUTED, false);
            38.0
        } else {
            12.0
        };
        let line = 20.0;
        let text = Rect::new(
            rect.x + left,
            rect.y + ((rect.h - line) / 2.0).round(),
            rect.w - left - 12.0,
            line,
        );
        let hint = match field {
            Field::Address => self.text.address_example,
            Field::Search => self.text.search,
            Field::Username | Field::Password => "",
        };
        self.output.fields.push((field, text, hint));
    }

    /// Icon, title and text in the middle of an otherwise empty area.
    pub fn notice(&mut self, area: Rect, title: &str, message: &str, retry: Option<Action>) -> f32 {
        let width = area.w.min(440.0);
        let mut place = Rect::new(area.x + (area.w - width) / 2.0, area.y + 48.0, width, 0.0);
        let title_style = Style::new(16.0, theme::TEXT)
            .weight(Weight::Semibold)
            .align(Align::Center);
        place.y += self.canvas.text(title, place, title_style) + 6.0;
        let message_style = Style::new(14.0, theme::MUTED).align(Align::Center).lines(0);
        place.y += self.canvas.text(message, place, message_style) + 16.0;
        if let Some(action) = retry {
            let label = self.text.retry;
            let button = self.button_width(label, false);
            let at = (area.x + (area.w - button) / 2.0, place.y);
            self.button(at, label, None, ButtonKind::Secondary, action);
            place.y += CONTROL_HEIGHT;
        }
        place.y + 48.0 - area.y
    }
}
