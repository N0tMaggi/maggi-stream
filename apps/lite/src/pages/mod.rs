//! What the panes look like. Views only read the app and describe it, every
//! change happens through an [`Action`].

mod controls;
mod detail;
mod home;
mod library;
mod media;
mod search;
mod settings;
mod shell;
pub mod together;
mod update;
mod welcome;

pub use controls::picture_controls;

use maggi_preload::Problem;

use crate::app::{Action, App, PaneId};
use crate::gfx::{Icon, Rect, Style};
use crate::menu;
use crate::player::view as player;
use crate::text::Text;
use crate::ui::{Frame, Target, theme};

pub const TITLE_BAR: f32 = 56.0;
const WINDOW_BUTTON: f32 = 46.0;
pub const WINDOW_BUTTONS: f32 = 3.0 * WINDOW_BUTTON;
const TIP: Style = Style::new(12.0, theme::TEXT);

pub fn draw(app: &App, frame: &mut Frame<'_>, pane: PaneId, rect: Rect) {
    match pane {
        PaneId::Page if app.browse.is_some() => shell::draw(app, frame, rect),
        PaneId::Page => welcome::draw(app, frame, rect),
        PaneId::Menu(level) => menu::draw(app, frame, level, rect),
        PaneId::Tip => tip(app, frame, rect),
        PaneId::Hint => together::draw_hint(app, frame, rect),
        _ => player::draw(app, frame, pane, rect),
    }
}

fn preload_problem(problem: Problem, text: &'static Text) -> &'static str {
    match problem {
        Problem::Space => text.preload_no_space,
        Problem::Connection => text.preload_no_connection,
        Problem::Disk => text.preload_no_disk,
    }
}

/// Minimise, maximise and close at the right end of `bar`.
pub fn window_buttons(app: &App, frame: &mut Frame<'_>, bar: Rect) {
    let text = frame.text;
    let maximize = if app.window.is_maximized() {
        text.restore
    } else {
        text.maximize
    };
    let mut place = Rect {
        x: bar.right() - WINDOW_BUTTONS,
        w: WINDOW_BUTTON,
        h: 36.0,
        ..bar
    };
    for (action, tip) in [
        (Action::Minimize, text.minimize),
        (Action::Maximize, maximize),
        (Action::Close, text.close),
    ] {
        let hovered = frame.hot(place, Target::Click(action.clone()), Some(tip));
        let close = action == Action::Close;
        if hovered {
            let fill = if close { theme::DANGER } else { theme::RAISED };
            frame.canvas.fill(place, fill);
        }
        let color = if app.active || hovered {
            theme::TEXT
        } else {
            theme::MUTED
        };
        let sign = place.center(10.0, 10.0);
        // Whole pixels, so that the thin lines stay sharp.
        let sign = Rect {
            x: sign.x.round(),
            y: sign.y.round(),
            ..sign
        };
        match action {
            Action::Minimize => frame
                .canvas
                .fill(Rect::new(sign.x, sign.y + 5.0, 10.0, 1.0), color),
            Action::Maximize if app.window.is_maximized() => {
                let front = Rect::new(sign.x, sign.y + 2.0, 8.0, 8.0);
                let top = Rect::new(sign.x + 2.0, sign.y, 8.0, 1.0);
                let side = Rect::new(sign.x + 9.0, sign.y, 1.0, 8.0);
                frame.canvas.stroke_round(front, 0.5, 1.0, color);
                frame.canvas.fill(top, color);
                frame.canvas.fill(side, color);
            }
            Action::Maximize => frame.canvas.stroke_round(sign, 0.5, 1.0, color),
            _ => frame
                .canvas
                .icon(Icon::X, place.center(17.0, 17.0), color, false),
        }
        place.x += WINDOW_BUTTON;
    }
}

/// Below its button, or above it where there is no room.
pub fn tip_rect(app: &App, text: &str, anchor: Rect) -> Rect {
    let width = app.measure(text, &TIP, f32::MAX).0 + 20.0;
    let height = 28.0;
    let below = anchor.bottom() + 6.0;
    Rect::new(
        (anchor.x + (anchor.w - width) / 2.0)
            .min(app.size.0 - width - 6.0)
            .max(6.0),
        if below + height + 6.0 < app.size.1 {
            below
        } else {
            anchor.y - height - 6.0
        },
        width,
        height,
    )
}

fn tip(app: &App, frame: &mut Frame<'_>, rect: Rect) {
    if let Some(text) = app.tip_text() {
        frame.canvas.fill_round(rect, 6.0, theme::SURFACE);
        frame.canvas.stroke_round(rect, 6.0, 1.0, theme::BORDER);
        frame.canvas.label(text, rect.inset(10.0, 0.0), TIP);
    }
}
