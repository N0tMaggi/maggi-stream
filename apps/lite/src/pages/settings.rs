use super::{picture_controls, preload_problem, update};
use crate::app::{Action, App, Check};
use crate::format;
use crate::gfx::{Icon, Rect, Style, Weight};
use crate::menu::Menu;
use crate::settings::SubtitlePreference;
use crate::text::Text;
use crate::ui::{ButtonKind, CONTROL_HEIGHT, Frame, theme};

const HEADING: Style = Style::new(18.0, theme::TEXT).weight(Weight::Semibold);
const LABEL: Style = Style::new(14.0, theme::TEXT).weight(Weight::Medium);
const NOTE: Style = Style::new(13.0, theme::MUTED).lines(0);
const MAX_WIDTH: f32 = 1120.0;
const GAP: f32 = 24.0;

enum Input {
    Select(String, Menu),
    Switch(bool, Action),
    /// Without an action it is disabled.
    Button(&'static str, Option<Icon>, Option<Action>),
}

struct Row {
    label: String,
    note: String,
    input: Input,
}

pub fn draw(app: &App, frame: &mut Frame<'_>, at: Rect) -> f32 {
    let text = frame.text;
    let settings = app.settings();
    let width = at.w.min(MAX_WIDTH);
    let at = Rect::new((at.x + (at.w - width) / 2.0).round(), at.y, width, 0.0);
    let mut place = at;
    let title = Style::new(24.0, theme::TEXT).weight(Weight::Semibold);
    place.y += frame.canvas.text(text.settings, place, title) + 20.0;

    let select = |label: &str, note: &str, value: String, menu| Row {
        label: label.into(),
        note: note.into(),
        input: Input::Select(value, menu),
    };
    let subtitles = match &settings.subtitle_language {
        SubtitlePreference::File => text.as_in_file,
        SubtitlePreference::Off => text.off,
        SubtitlePreference::Language(code) => app.track_language_name(code),
    };
    let audio = settings
        .audio_language
        .as_deref()
        .map_or(text.as_in_file, |code| app.track_language_name(code));
    let user = app.session.user().map_or("", |user| user.name.as_str());
    let general = [
        select(
            text.language,
            text.language_hint,
            app.language_name(settings.language).into(),
            Menu::Language,
        ),
        Row {
            label: text.account.into(),
            note: format!("{}\n{}", (text.signed_in_as)(user), app.server_name),
            input: Input::Button(text.sign_out, Some(Icon::LogOut), Some(Action::SignOut)),
        },
    ];
    let version = app.installed_version().to_string();
    let (note, button) = update_state(app, text);
    let updates = [
        Row {
            label: (text.installed_version)(&version),
            note,
            input: button,
        },
        Row {
            label: text.check_updates.into(),
            note: text.check_updates_hint.into(),
            input: Input::Switch(settings.check_updates, Action::ToggleUpdates),
        },
    ];
    let general: Vec<Row> = general.into_iter().chain(updates).collect();
    let mut playback = vec![
        select(
            text.quality,
            text.quality_hint,
            app.quality_name(settings.max_bitrate),
            Menu::Quality,
        ),
        select(
            text.audio_language,
            text.audio_language_hint,
            audio.into(),
            Menu::AudioLanguage,
        ),
        select(
            text.subtitles,
            text.subtitle_language_hint,
            subtitles.into(),
            Menu::SubtitleLanguage,
        ),
        Row {
            label: text.autoplay.into(),
            note: text.autoplay_hint.into(),
            input: Input::Switch(settings.autoplay_next, Action::ToggleAutoplay),
        },
        select(
            text.preload_next,
            if settings.max_bitrate.is_none() {
                text.preload_next_hint
            } else {
                text.preload_needs_original
            },
            app.preload_episodes_name(settings.preload_episodes),
            Menu::PreloadEpisodes,
        ),
        select(
            text.preload_space,
            &preload_note(app, text),
            app.preload_space_name(settings.preload_gigabytes),
            Menu::PreloadSpace,
        ),
    ];
    if app.preload.bytes > 0 {
        playback.push(Row {
            label: text.preload_clear.into(),
            note: text.preload_clear_hint.into(),
            input: Input::Button(text.preload_clear, None, Some(Action::ClearPreloaded)),
        });
    }
    // Side by side as soon as both have room, otherwise one below the other.
    if width > 860.0 {
        let half = Rect {
            w: (width - GAP) / 2.0,
            ..place
        };
        let left = section(frame, text.general, &general, half);
        let right = section(
            frame,
            text.playback,
            &playback,
            half.offset(half.w + GAP, 0.0),
        );
        place.y += left.max(right) + 32.0;
    } else {
        place.y += section(frame, text.general, &general, place) + GAP;
        place.y += section(frame, text.playback, &playback, place) + 32.0;
    }

    let mut heading = place;
    let reset = frame.button_width(text.reset_picture, true);
    if width > 520.0 {
        let at = (place.right() - reset, place.y);
        let icon = Some(Icon::RotateCcw);
        frame.button(
            at,
            text.reset_picture,
            icon,
            ButtonKind::Secondary,
            Action::ResetPicture,
        );
        heading.w -= reset + GAP;
    }
    place.y += frame.canvas.text(text.picture_settings, heading, HEADING) + 2.0;
    heading.y = place.y;
    place.y += frame.canvas.text(text.picture_hint, heading, NOTE) + 16.0;
    let preset = [select(
        text.preset,
        preset_note(app, text),
        settings.picture.name(text),
        Menu::Presets,
    )];
    place.y += rows(frame, &preset, place) + GAP;
    place.y += picture_controls(app, frame, place) + GAP;
    place.y += frame.canvas.text(text.stored_here, place, NOTE);
    place.y - at.y
}

/// What to say about new versions, and the button that fits.
fn update_state(app: &App, text: &'static Text) -> (String, Input) {
    if let Some(version) = app.update.found {
        let view = update::view(app, text, version);
        let (label, action) = view.button.unzip();
        let label = label.unwrap_or(text.update_now);
        return (view.message, Input::Button(label, None, action));
    }
    let (note, action) = match app.update.check {
        Check::None => (text.installed_hint, Some(Action::CheckUpdates)),
        Check::Running => (text.checking, None),
        Check::Done => (text.up_to_date, Some(Action::CheckUpdates)),
        Check::Failed => (text.check_failed, Some(Action::CheckUpdates)),
    };
    (note.into(), Input::Button(text.check_now, None, action))
}

/// The space in use, and what is wrong if nothing is loaded any more.
fn preload_note(app: &App, text: &'static Text) -> String {
    let used = match app.preload.bytes {
        0 => text.preload_unused.to_owned(),
        bytes => (text.preload_used)(&format::size(bytes, text)),
    };
    match app.preload.problem {
        Some(problem) => format!("{used} {}", preload_problem(problem, text)),
        None => used,
    }
}

fn preset_note(app: &App, text: &'static Text) -> &'static str {
    let id = app.settings().picture.preset.as_deref();
    let mut presets = text.picture.presets.iter();
    presets
        .find(|preset| Some(preset.id) == id)
        .map_or("", |preset| preset.description)
}

fn section(frame: &mut Frame<'_>, title: &str, content: &[Row], at: Rect) -> f32 {
    let height = frame.canvas.text(title, at, HEADING) + 12.0;
    height + rows(frame, content, at.offset(0.0, height))
}

fn rows(frame: &mut Frame<'_>, rows: &[Row], at: Rect) -> f32 {
    let layout: Vec<(f32, f32)> = rows
        .iter()
        .map(|row| {
            let input = match &row.input {
                Input::Select(value, _) => frame.select_width(value).clamp(150.0, 240.0),
                Input::Switch(..) => 40.0,
                Input::Button(label, icon, _) => frame.button_width(label, icon.is_some()),
            };
            let room = at.w - input - 32.0 - 20.0;
            let note = frame.canvas.gfx.measure(&row.note, &NOTE, room).1;
            (input, (note + 22.0).max(CONTROL_HEIGHT) + 28.0)
        })
        .collect();
    let card = Rect {
        h: layout.iter().map(|(_, height)| height).sum(),
        ..at
    };
    frame.canvas.fill_round(card, 12.0, theme::SURFACE);
    frame.canvas.stroke_round(card, 12.0, 1.0, theme::LINE);
    let mut y = card.y;
    for (index, (row, (input, height))) in rows.iter().zip(layout).enumerate() {
        if index > 0 {
            frame
                .canvas
                .fill(Rect::new(card.x, y, card.w, 1.0), theme::LINE);
        }
        let mut line = Rect::new(card.x, y, card.w, height).inset(16.0, 14.0);
        let place = line.take_right(input);
        line.w -= 20.0;
        let label = frame.canvas.text(&row.label, line, LABEL);
        frame
            .canvas
            .text(&row.note, line.offset(0.0, label + 2.0), NOTE);
        match &row.input {
            Input::Select(value, menu) => {
                let button = place.center(input, CONTROL_HEIGHT);
                frame.select(button, value, Action::OpenMenu(*menu, button));
            }
            Input::Switch(on, action) => {
                frame.switch(place.center(40.0, 22.0), *on, Some(action.clone()));
            }
            Input::Button(label, icon, action) => {
                let button = place.center(input, CONTROL_HEIGHT);
                let action = action.clone();
                frame.button_in(button, label, *icon, ButtonKind::Secondary, action);
            }
        }
        y += height;
    }
    card.h
}
