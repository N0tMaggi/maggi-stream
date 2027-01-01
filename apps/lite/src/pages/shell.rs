//! Sidebar and header around the pages.

use maggi_jellyfin::LibraryKind;

use super::media::NOTE;
use super::update::UpdateView;
use super::{
    TITLE_BAR, WINDOW_BUTTONS, detail, home, library, search, settings, together, update,
    window_buttons,
};
use crate::app::browse::{Browse, Page, Route};
use crate::app::{Action, App, GroupAction, Step};
use crate::gfx::{Icon, Rect, Style, Weight};
use crate::ui::{ButtonKind, Field, Frame, ScrollId, Target, theme};

const SIDEBAR: f32 = 232.0;
const NOTICE: f32 = 44.0;
const NARROW_SIDEBAR: f32 = 60.0;
/// Below this width the sidebar shows icons only.
const WIDE: f32 = 960.0;

pub fn draw(app: &App, frame: &mut Frame<'_>, window: Rect) {
    let Some(browse) = &app.browse else { return };
    let mut rest = window;
    let wide = window.w >= WIDE;
    let sidebar = rest.take_left(if wide { SIDEBAR } else { NARROW_SIDEBAR });
    let header = rest.take_top(TITLE_BAR);
    // The settings show the update themselves, only without a second button.
    let in_settings = matches!(browse.page, Page::Settings);
    let failed = matches!(app.update.step, Step::Failed(_));
    let announces = app.update.announced && (failed || !in_settings);
    if let Some(message) = app.notice {
        let view = UpdateView {
            message: message.into(),
            button: None,
            other: None,
            can_wait: true,
        };
        draw_notice(frame, view, frame.text.close, rest.take_top(NOTICE));
    } else if app.together.can_follow() && !matches!(browse.page, Page::Together) {
        let text = frame.text;
        let follow = Action::Group(GroupAction::Follow);
        let view = UpdateView {
            message: text.together_without_you.into(),
            button: Some((text.together_follow, follow)),
            other: Some((text.together_leave, Action::Group(GroupAction::Leave))),
            can_wait: false,
        };
        draw_notice(frame, view, text.close, rest.take_top(NOTICE));
    } else if let Some(version) = app.update.found.filter(|_| announces) {
        let view = update::view(app, frame.text, version);
        draw_notice(frame, view, frame.text.update_later, rest.take_top(NOTICE));
    }

    frame.scrolled(ScrollId::Page, rest, |frame, content| {
        let space = if wide { 40.0 } else { 24.0 };
        let content = content.inset(space, 0.0);
        let content = content.offset(0.0, 28.0);
        let height = match &browse.page {
            Page::Released => frame.notice(content, frame.text.loading, "", None),
            Page::Home(page) => home::draw(browse, page, frame, content),
            Page::Library(grid) => library::draw(app, browse, grid, frame, content, rest),
            Page::Item(page) => detail::draw(page, &app.preload, frame, content),
            Page::Search(found) => search::draw(browse, found, frame, content),
            Page::Together => together::draw(app, frame, content),
            Page::Settings => settings::draw(app, frame, content),
        };
        height + 56.0
    });

    draw_header(app, frame, header);
    draw_sidebar(app, browse, frame, sidebar, wide);
}

fn draw_header(app: &App, frame: &mut Frame<'_>, header: Rect) {
    frame.hot(header, Target::Caption, None);
    let line = Rect::new(header.x, header.bottom() - 1.0, header.w, 1.0);
    frame.canvas.fill(line, theme::LINE);
    let mut inner = header.inset(12.0, 10.0);
    let back = inner.take_left(36.0);
    if app.can_go_back() {
        let tip = frame.text.back;
        frame.icon_button(back, Icon::ArrowLeft, tip, Action::Back, false);
    }
    inner.x += 12.0;
    let room = header.right() - WINDOW_BUTTONS - 24.0 - inner.x;
    frame.field(
        Field::Search,
        Rect {
            w: room.min(420.0),
            ..inner
        },
    );
    window_buttons(app, frame, header);
}

fn draw_notice(frame: &mut Frame<'_>, view: UpdateView, close: &'static str, mut line: Rect) {
    frame.canvas.fill(line, theme::SURFACE);
    let edge = Rect::new(line.x, line.bottom() - 1.0, line.w, 1.0);
    frame.canvas.fill(edge, theme::LINE);
    frame.hot(line, Target::Nothing, None);
    let end = line.take_right(48.0).center(32.0, 32.0);
    if view.can_wait {
        frame.icon_button(end, Icon::X, close, Action::DismissNotice, false);
    }
    for (label, action) in [view.button, view.other].into_iter().flatten() {
        let width = frame.button_width(label, false);
        let button = line.take_right(width).center(width, 32.0);
        frame.button_in(button, label, None, ButtonKind::Secondary, Some(action));
        line.w -= 8.0;
    }
    let style = Style::new(14.0, theme::TEXT);
    frame
        .canvas
        .label(&view.message, line.inset(20.0, 0.0), style);
}

fn draw_sidebar(app: &App, browse: &Browse, frame: &mut Frame<'_>, bar: Rect, wide: bool) {
    frame.canvas.fill(bar, theme::SURFACE);
    frame
        .canvas
        .fill(Rect::new(bar.right() - 1.0, bar.y, 1.0, bar.h), theme::LINE);
    let mut rest = bar;
    let brand = rest.take_top(TITLE_BAR);
    frame.hot(brand, Target::Caption, None);
    app.draw_logo(frame, Rect::new(bar.x + 14.0, brand.y + 12.0, 32.0, 32.0));
    if wide {
        let name = Rect::new(bar.x + 56.0, brand.y + 10.0, bar.w - 68.0, 20.0);
        let style = Style::new(14.0, theme::TEXT).weight(Weight::Semibold);
        frame.canvas.text(crate::NAME, name, style);
        frame
            .canvas
            .text(&app.server_name, name.offset(0.0, 19.0), NOTE);
    }

    let account = Rect::new(bar.x, bar.bottom() - 60.0, bar.w - 1.0, 60.0);
    rest.h -= account.h;
    let text = frame.text;
    let libraries = browse.libraries.ready().map_or(&[][..], Vec::as_slice);
    frame.scrolled(ScrollId::Sidebar, rest, |frame, content| {
        let mut place = Rect::new(content.x + 8.0, content.y + 8.0, content.w - 17.0, 36.0);
        let mut entry = |label: &str, icon: Icon, route: Route| {
            let active = match (&route, &browse.route) {
                (Route::Home, Route::Home)
                | (Route::Together, Route::Together)
                | (Route::Settings, Route::Settings) => true,
                (Route::Library(a), Route::Library(b)) => a == b,
                _ => false,
            };
            sidebar_entry(frame, place, label, icon, active, wide, route);
            place.y += 38.0;
        };
        entry(text.home, Icon::House, Route::Home);
        for library in libraries {
            let icon = match library.kind {
                LibraryKind::Movies => Icon::Clapperboard,
                LibraryKind::Series => Icon::Tv,
                LibraryKind::Mixed => Icon::Library,
            };
            entry(&library.name, icon, Route::Library(library.id.clone()));
        }
        entry(text.together, Icon::UsersRound, Route::Together);
        entry(text.settings, Icon::Settings, Route::Settings);
        place.y + 8.0 - content.y
    });

    frame.canvas.fill(Rect { h: 1.0, ..account }, theme::LINE);
    let button = if wide {
        Rect::new(account.right() - 48.0, account.y + 12.0, 36.0, 36.0)
    } else {
        account.center(36.0, 36.0)
    };
    if wide && let Some(user) = app.session.user() {
        let icon = Rect::new(account.x + 18.0, account.y + 22.0, 16.0, 16.0);
        frame.canvas.icon(Icon::UserRound, icon, theme::TEXT, false);
        let name = Rect::new(account.x + 46.0, account.y, account.w - 100.0, account.h);
        frame
            .canvas
            .label(&user.name, name, Style::new(14.0, theme::TEXT));
    }
    frame.icon_button(button, Icon::LogOut, text.sign_out, Action::SignOut, false);
}

fn sidebar_entry(
    frame: &mut Frame<'_>,
    rect: Rect,
    label: &str,
    icon: Icon,
    active: bool,
    wide: bool,
    route: Route,
) {
    let hovered = frame.click(rect, Action::Open(route));
    if active || hovered {
        frame.canvas.fill_round(rect, theme::RADIUS, theme::RAISED);
    }
    if active {
        let mark = Rect::new(rect.x, rect.y + 8.0, 3.0, rect.h - 16.0);
        frame.canvas.fill_round(mark, 1.5, theme::ACCENT);
    }
    if frame.focused() {
        frame
            .canvas
            .stroke_round(rect, theme::RADIUS, 2.0, theme::ACCENT);
    }
    let sign = Rect::new(rect.x + 13.0, rect.y + 10.0, 16.0, 16.0);
    frame.canvas.icon(icon, sign, theme::TEXT, false);
    if wide {
        let weight = if active {
            Weight::Medium
        } else {
            Weight::Regular
        };
        let text = Rect::new(rect.x + 42.0, rect.y, rect.w - 50.0, rect.h);
        frame
            .canvas
            .label(label, text, Style::new(14.0, theme::TEXT).weight(weight));
    }
}
