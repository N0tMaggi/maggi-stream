//! Menus: the right-click menu of the player with everything about the picture,
//! and the lists behind the buttons. All are described as data.

use maggi_jellyfin::SortBy;
use maggi_mpv::enhance::{Engine, controls, groups};

use crate::app::browse::Page;
use crate::app::{Action, App, PaneId, PlayerAction};
use crate::format;
use crate::gfx::{Icon, Rect, Style, Weight};
use crate::picture;
use crate::player::{Panel, tracks};
use crate::settings::{GIGABYTE, PRELOAD_EPISODES, PRELOAD_GIGABYTES, SubtitlePreference};
use crate::text::Language;
use crate::ui::{Frame, Key, KeyCode, ScrollId, Target, theme};

const ROW: f32 = 32.0;
const HEADING: f32 = 28.0;
const SEPARATOR: f32 = 9.0;
const PADDING: f32 = 4.0;
const BORDER: f32 = 1.0;
const MARGIN: f32 = 8.0;
const LABEL: Style = Style::new(14.0, theme::TEXT);
const NOTE: Style = Style::new(12.0, theme::MUTED).weight(Weight::Medium);

pub const QUALITIES: [u64; 7] = [
    40_000_000, 20_000_000, 12_000_000, 8_000_000, 4_000_000, 2_000_000, 1_000_000,
];
pub const SPEEDS: [f64; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
pub const SORTS: [SortBy; 4] = [
    SortBy::Name,
    SortBy::Added,
    SortBy::Released,
    SortBy::Rating,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// The right-click menu.
    Picture,
    Presets,
    /// Settings of a group, by its id.
    Group(&'static str),
    /// Values of a setting, by its key.
    Control(&'static str),
    Tracks,
    Playback,
    Versions,
    Seasons,
    Sort,
    Language,
    AudioLanguage,
    SubtitleLanguage,
    Quality,
    PreloadEpisodes,
    PreloadSpace,
}

pub enum Entry {
    Heading(String),
    Separator,
    Item {
        label: String,
        detail: String,
        checked: bool,
        /// `None` when it has no effect right now.
        action: Option<Action>,
    },
    Submenu {
        label: String,
        detail: String,
        menu: Menu,
        enabled: bool,
    },
}

impl Entry {
    fn height(&self) -> f32 {
        match self {
            Self::Heading(_) => HEADING,
            Self::Separator => SEPARATOR,
            _ => ROW,
        }
    }

    fn selectable(&self) -> bool {
        match self {
            Self::Item { action, .. } => action.is_some(),
            Self::Submenu { enabled, .. } => *enabled,
            _ => false,
        }
    }
}

fn item(label: impl Into<String>, checked: bool, action: Action) -> Entry {
    Entry::Item {
        label: label.into(),
        detail: String::new(),
        checked,
        action: Some(action),
    }
}

pub struct OpenMenu {
    pub menu: Menu,
    /// What it belongs to: a button, or the entry of the menu to the left.
    anchor: Rect,
    /// Entry under the pointer or chosen with the keyboard.
    current: Option<usize>,
}

impl OpenMenu {
    pub fn new(menu: Menu, anchor: Rect) -> Self {
        Self {
            menu,
            anchor,
            current: None,
        }
    }
}

impl App {
    pub fn menu_entries(&self, menu: Menu) -> Vec<Entry> {
        match menu {
            Menu::Picture => self.picture_menu(),
            Menu::Presets => self.preset_entries(),
            Menu::Group(id) => self.group_menu(id),
            Menu::Control(key) => self.control_menu(key),
            Menu::Tracks => self.tracks_menu(),
            Menu::Playback => self.playback_menu(),
            Menu::Versions => self.versions_menu(),
            Menu::Seasons => self.seasons_menu(),
            Menu::Sort => self.sort_menu(),
            Menu::Language => self.language_menu(),
            Menu::AudioLanguage => self.audio_language_menu(),
            Menu::SubtitleLanguage => self.subtitle_language_menu(),
            Menu::Quality => self.quality_entries(self.settings().max_bitrate, Action::SetQuality),
            Menu::PreloadEpisodes => self.preload_episodes_menu(),
            Menu::PreloadSpace => self.preload_space_menu(),
        }
    }

    fn preset_entries(&self) -> Vec<Entry> {
        let picture = &self.settings().picture;
        let changed = picture.is_changed();
        self.text
            .picture
            .presets
            .iter()
            .map(|preset| {
                let chosen = picture.preset.as_deref() == Some(preset.id);
                Entry::Item {
                    label: preset.name.into(),
                    detail: if chosen && changed {
                        self.text.changed.into()
                    } else {
                        String::new()
                    },
                    checked: chosen,
                    action: Some(Action::Preset(preset.id)),
                }
            })
            .collect()
    }

    fn picture_menu(&self) -> Vec<Entry> {
        let text = self.text;
        let mut entries = vec![Entry::Heading(text.preset.into())];
        entries.extend(self.preset_entries());
        entries.push(Entry::Separator);
        for ((id, _), group) in groups().iter().zip(&text.picture.groups) {
            entries.push(Entry::Submenu {
                label: group.label.into(),
                detail: String::new(),
                menu: Menu::Group(id),
                enabled: true,
            });
        }
        entries.push(Entry::Separator);
        let player = self.player.as_ref();
        let custom = self.settings().picture.values.engine == Engine::Custom;
        entries.push(item(
            text.compare,
            custom && player.is_some_and(|player| player.comparing),
            Action::Player(PlayerAction::ToggleCompare),
        ));
        entries.push(item(
            text.statistics,
            player.is_some_and(|player| player.stats_shown),
            Action::Player(PlayerAction::ToggleStats),
        ));
        entries.push(item(
            text.picture_settings,
            player.is_some_and(|player| player.panel == Some(Panel::Picture)),
            Action::Player(PlayerAction::TogglePanel),
        ));
        entries.push(Entry::Separator);
        entries.push(item(text.reset_picture, false, Action::ResetPicture));
        entries
    }

    fn group_menu(&self, id: &'static str) -> Vec<Entry> {
        let text = self.text;
        let settings = &self.settings().picture.values;
        let can = self.capabilities();
        let values = picture::values(settings);
        let mut entries = Vec::new();
        if let Some(problem) = picture::group_problem(id, settings, can, text) {
            entries.push(Entry::Heading(problem.into()));
        }
        for control in controls().iter().filter(|control| control.group == id) {
            entries.push(Entry::Submenu {
                label: text
                    .picture
                    .control(control.key)
                    .map_or(control.label, |c| c.label)
                    .into(),
                detail: picture::display(control, &values[control.key], text),
                menu: Menu::Control(control.key),
                enabled: picture::problem(control.key, settings, can, text).is_none(),
            });
        }
        entries
    }

    fn control_menu(&self, key: &'static str) -> Vec<Entry> {
        let Some(control) = picture::control(key) else {
            return Vec::new();
        };
        let current = &picture::values(&self.settings().picture.values)[key];
        picture::choices(control, current)
            .into_iter()
            .map(|value| {
                item(
                    picture::display(control, &value, self.text),
                    value == *current,
                    Action::SetControl(key, value),
                )
            })
            .collect()
    }

    fn tracks_menu(&self) -> Vec<Entry> {
        let Some(source) = self.player.as_ref().and_then(|p| p.source.as_ref()) else {
            return Vec::new();
        };
        let mut entries = vec![Entry::Heading(self.text.audio.into())];
        entries.extend(source.version.audio.iter().map(|track| {
            item(
                track.label.clone(),
                source.audio_index == Some(track.index),
                Action::Player(PlayerAction::Audio(track.index)),
            )
        }));
        entries.push(Entry::Separator);
        entries.push(Entry::Heading(self.text.subtitles.into()));
        entries.push(item(
            self.text.off,
            source.subtitle_index.is_none(),
            Action::Player(PlayerAction::Subtitles(None)),
        ));
        entries.extend(source.version.subtitles.iter().map(|track| {
            item(
                track.label.clone(),
                source.subtitle_index == Some(track.index),
                Action::Player(PlayerAction::Subtitles(Some(track.index))),
            )
        }));
        entries
    }

    fn playback_menu(&self) -> Vec<Entry> {
        let Some(player) = &self.player else {
            return Vec::new();
        };
        let mut entries = Vec::new();
        // In a group the speed is what keeps everybody in step.
        if !self.together.is_in_step() {
            entries.push(Entry::Heading(self.text.speed.into()));
            entries.extend(SPEEDS.iter().map(|speed| {
                item(
                    format!(
                        "{}×",
                        format::number(*speed, 2, self.text.decimal_separator)
                    ),
                    (player.state.rate - speed).abs() < 0.01,
                    Action::Player(PlayerAction::Speed(*speed)),
                )
            }));
            entries.push(Entry::Separator);
        }
        let versions = player.details.as_ref().map_or(&[][..], |d| &d.versions);
        if versions.len() > 1 {
            entries.push(Entry::Heading(self.text.version.into()));
            let current = player.source.as_ref().map(|source| &source.version_id);
            entries.extend(versions.iter().map(|version| {
                item(
                    version.name.clone(),
                    current == Some(&version.id),
                    Action::Player(PlayerAction::Version(version.id.clone())),
                )
            }));
            entries.push(Entry::Separator);
        }
        entries.push(Entry::Heading(self.text.quality.into()));
        entries.extend(self.quality_entries(player.request.max_bitrate, |limit| {
            Action::Player(PlayerAction::Quality(limit))
        }));
        entries
    }

    fn quality_entries(
        &self,
        current: Option<u64>,
        action: impl Fn(Option<u64>) -> Action,
    ) -> Vec<Entry> {
        std::iter::once(None)
            .chain(QUALITIES.map(Some))
            .map(|limit| item(self.quality_name(limit), limit == current, action(limit)))
            .collect()
    }

    pub fn quality_name(&self, limit: Option<u64>) -> String {
        limit.map_or_else(
            || self.text.original_quality.to_owned(),
            |limit| (self.text.up_to)(&format::bitrate(limit, self.text)),
        )
    }

    fn preload_episodes_menu(&self) -> Vec<Entry> {
        let current = self.settings().preload_episodes;
        PRELOAD_EPISODES
            .map(|count| {
                let name = self.preload_episodes_name(count);
                item(name, count == current, Action::SetPreloadEpisodes(count))
            })
            .into()
    }

    pub fn preload_episodes_name(&self, count: usize) -> String {
        match count {
            0 => self.text.off.to_owned(),
            count => (self.text.preload_episodes)(count),
        }
    }

    fn preload_space_menu(&self) -> Vec<Entry> {
        let current = self.settings().preload_gigabytes;
        PRELOAD_GIGABYTES
            .map(|size| {
                let name = self.preload_space_name(size);
                item(name, size == current, Action::SetPreloadSpace(size))
            })
            .into()
    }

    pub fn preload_space_name(&self, gigabytes: u64) -> String {
        (self.text.up_to)(&format::size(gigabytes * GIGABYTE, self.text))
    }

    fn versions_menu(&self) -> Vec<Entry> {
        let Some(Page::Item(detail)) = self.browse.as_ref().map(|b| &b.page) else {
            return Vec::new();
        };
        let versions = detail.item.ready().map_or(&[][..], |d| &d.versions);
        versions
            .iter()
            .enumerate()
            .map(|(index, version)| {
                item(
                    version.name.clone(),
                    index == detail.version,
                    Action::SelectVersion(index),
                )
            })
            .collect()
    }

    fn seasons_menu(&self) -> Vec<Entry> {
        let Some(Page::Item(detail)) = self.browse.as_ref().map(|b| &b.page) else {
            return Vec::new();
        };
        detail
            .seasons
            .iter()
            .enumerate()
            .map(|(index, season)| {
                item(
                    season.title.clone(),
                    index == detail.season,
                    Action::SelectSeason(index),
                )
            })
            .collect()
    }

    fn sort_menu(&self) -> Vec<Entry> {
        let current = match self.browse.as_ref().map(|b| &b.page) {
            Some(Page::Library(grid)) => Some(grid.sort),
            _ => None,
        };
        SORTS
            .iter()
            .map(|sort| {
                item(
                    self.sort_name(*sort),
                    Some(*sort) == current,
                    Action::Sort(*sort),
                )
            })
            .collect()
    }

    pub fn sort_name(&self, sort: SortBy) -> &'static str {
        match sort {
            SortBy::Added => self.text.sort_added,
            SortBy::Released => self.text.sort_released,
            SortBy::Rating => self.text.sort_rating,
            SortBy::Name | SortBy::Random => self.text.sort_name,
        }
    }

    fn language_menu(&self) -> Vec<Entry> {
        [None, Some(Language::English), Some(Language::German)]
            .map(|language| {
                item(
                    self.language_name(language),
                    self.settings().language == language,
                    Action::SetLanguage(language),
                )
            })
            .into()
    }

    /// Languages are written the way their speakers do.
    pub fn language_name(&self, language: Option<Language>) -> &'static str {
        match language {
            None => self.text.language_auto,
            Some(Language::English) => "English",
            Some(Language::German) => "Deutsch",
        }
    }

    fn track_languages(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        let codes = tracks::LANGUAGES.iter().map(|(code, _)| *code);
        codes.zip(self.text.track_languages.iter().copied())
    }

    pub fn track_language_name(&self, code: &str) -> &'static str {
        self.track_languages()
            .find(|(known, _)| *known == code)
            .map_or(self.text.as_in_file, |(_, name)| name)
    }

    fn audio_language_menu(&self) -> Vec<Entry> {
        let current = self.settings().audio_language.as_deref();
        std::iter::once((None, self.text.as_in_file))
            .chain(
                self.track_languages()
                    .map(|(code, name)| (Some(code), name)),
            )
            .map(|(code, name)| item(name, code == current, Action::SetAudioLanguage(code)))
            .collect()
    }

    fn subtitle_language_menu(&self) -> Vec<Entry> {
        let current = &self.settings().subtitle_language;
        [
            (SubtitlePreference::File, self.text.as_in_file),
            (SubtitlePreference::Off, self.text.off),
        ]
        .into_iter()
        .chain(
            self.track_languages()
                .map(|(code, name)| (SubtitlePreference::Language(code.into()), name)),
        )
        .map(|(choice, name)| item(name, choice == *current, Action::SetSubtitles(choice)))
        .collect()
    }

    // --- Place and pointer ---

    /// Below its button, or beside its entry, and always inside the window.
    pub fn menu_rect(&self, level: usize) -> Rect {
        let Some(open) = self.menus.get(level) else {
            return Rect::default();
        };
        let entries = self.menu_entries(open.menu);
        let width = entries
            .iter()
            .map(|entry| match entry {
                Entry::Item { label, detail, .. } | Entry::Submenu { label, detail, .. } => {
                    let gap = if detail.is_empty() { 0.0 } else { 24.0 };
                    let width = |text| self.measure(text, &LABEL, f32::MAX).0;
                    width(label) + gap + width(detail) + 68.0
                }
                Entry::Heading(label) => self.measure(label, &NOTE, f32::MAX).0 + 28.0,
                Entry::Separator => 0.0,
            })
            .fold(200.0, f32::max)
            .min(420.0)
            .ceil();
        let height = entries.iter().map(Entry::height).sum::<f32>() + 2.0 * (PADDING + BORDER);
        place_menu(open.anchor, (width, height), self.size, level > 0)
    }

    /// The entry at `point` and its place in the window.
    fn entry_at(&self, level: usize, point: (f32, f32)) -> Option<(usize, Rect)> {
        let rect = self.menu_rect(level);
        if !rect.contains(point) {
            return None;
        }
        let scroll = self.scrolls.get(ScrollId::Menu(level)).now;
        rows(
            &self.menu_entries(self.menus.get(level)?.menu),
            rect.inset(BORDER, BORDER),
            scroll,
        )
        .enumerate()
        .find(|(_, row)| row.contains(point))
    }

    /// Follows the pointer and opens submenus.
    pub fn hover_menu(&mut self, point: (f32, f32)) {
        for level in (0..self.menus.len()).rev() {
            if let Some((index, row)) = self.entry_at(level, point) {
                if self.menus[level].current != Some(index) {
                    self.choose_entry(level, index, row);
                }
                return;
            }
        }
    }

    fn choose_entry(&mut self, level: usize, index: usize, row: Rect) {
        self.menus.truncate(level + 1);
        self.menus[level].current = Some(index);
        self.redraw_pane(PaneId::Menu(level));
        let entries = self.menu_entries(self.menus[level].menu);
        if let Some(Entry::Submenu {
            menu,
            enabled: true,
            ..
        }) = entries.get(index)
        {
            self.scrolls.forget(ScrollId::Menu(level + 1));
            self.menus.push(OpenMenu::new(*menu, row));
            // The pane may still show the menu that was open before.
            self.redraw_pane(PaneId::Menu(level + 1));
        }
    }

    pub fn menu_key(&mut self, key: Key) {
        let is = |code| key.code == code;
        // The last menu with a chosen entry has the keyboard.
        let level = self
            .menus
            .iter()
            .rposition(|menu| menu.current.is_some())
            .unwrap_or(0);
        let entries = self.menu_entries(self.menus[level].menu);
        let current = self.menus[level].current;
        if is(KeyCode::Escape) {
            self.menus.clear();
        } else if is(KeyCode::Left) && level > 0 {
            self.menus.truncate(level + 1);
            self.menus[level].current = None;
            self.redraw_pane(PaneId::Menu(level));
        } else if is(KeyCode::Right) && self.menus.len() > level + 1 {
            self.step_menu(level + 1, false);
        } else if is(KeyCode::Down) || is(KeyCode::Up) {
            self.step_menu(level, is(KeyCode::Up));
        } else if (is(KeyCode::Return) || is(KeyCode::Space))
            && let Some(Entry::Item {
                action: Some(action),
                ..
            }) = current.and_then(|index| entries.into_iter().nth(index))
        {
            self.perform(action);
        }
    }

    /// Moves the choice to the next entry that can be used.
    fn step_menu(&mut self, level: usize, up: bool) {
        let entries = self.menu_entries(self.menus[level].menu);
        let count = entries.len();
        let start = self.menus[level].current;
        let order = (1..=count).map(|step| match (start, up) {
            (Some(at), false) => (at + step) % count,
            (Some(at), true) => (at + count - step) % count,
            (None, false) => step - 1,
            (None, true) => count - step,
        });
        let Some(index) = order.into_iter().find(|index| entries[*index].selectable()) else {
            return;
        };
        let rect = self.menu_rect(level).inset(BORDER, BORDER);
        let id = ScrollId::Menu(level);
        let scroll = self.scrolls.get(id).now;
        let Some(row) = rows(&entries, rect, scroll).nth(index) else {
            return;
        };
        let hidden =
            (row.bottom() - rect.bottom() + PADDING).max(0.0) - (rect.y + PADDING - row.y).max(0.0);
        if hidden != 0.0 {
            self.scrolls.jump(id, scroll + hidden);
        }
        self.choose_entry(level, index, row.offset(0.0, -hidden));
    }
}

fn rows(entries: &[Entry], rect: Rect, scroll: f32) -> impl Iterator<Item = Rect> {
    let mut y = rect.y + PADDING - scroll;
    entries.iter().map(move |entry| {
        let row = Rect::new(rect.x, y, rect.w, entry.height());
        y = row.bottom();
        row
    })
}

fn place_menu(anchor: Rect, (width, height): (f32, f32), window: (f32, f32), beside: bool) -> Rect {
    let height = height.min(window.1 - 2.0 * MARGIN);
    let (x, y) = if beside {
        let right = anchor.right() - 2.0;
        let fits = right + width + MARGIN <= window.0;
        let left = anchor.x - width + 2.0;
        (if fits { right } else { left }, anchor.y - PADDING)
    } else {
        let gap = if anchor.h > 0.0 { 4.0 } else { 0.0 };
        let below = anchor.bottom() + gap;
        let above = anchor.y - height - gap;
        let fits = below + height + MARGIN <= window.1;
        (anchor.x, if fits || above < MARGIN { below } else { above })
    };
    Rect::new(
        x.min(window.0 - width - MARGIN).max(MARGIN),
        y.min(window.1 - height - MARGIN).max(MARGIN),
        width,
        height,
    )
}

pub fn draw(app: &App, frame: &mut Frame<'_>, level: usize, rect: Rect) {
    let Some(open) = app.menus.get(level) else {
        return;
    };
    let entries = app.menu_entries(open.menu);
    frame.canvas.fill_round(rect, theme::RADIUS, theme::SURFACE);
    frame
        .canvas
        .stroke_round(rect, theme::RADIUS, 1.0, theme::BORDER);
    frame.hot(rect, Target::Nothing, None);
    let inner = rect.inset(BORDER, BORDER);
    frame.scrolled(ScrollId::Menu(level), inner, |frame, content| {
        let mut end = content.y;
        for (index, (entry, row)) in entries.iter().zip(rows(&entries, content, 0.0)).enumerate() {
            draw_entry(frame, entry, row, open.current == Some(index));
            end = row.bottom();
        }
        end + PADDING - content.y
    });
}

fn draw_entry(frame: &mut Frame<'_>, entry: &Entry, row: Rect, current: bool) {
    let fade = |enabled: bool, style: Style| Style {
        color: if enabled {
            style.color
        } else {
            theme::MUTED.with_alpha(0.6)
        },
        ..style
    };
    let (label, detail, enabled) = match entry {
        Entry::Heading(label) => {
            return frame.canvas.label(label, row.inset(10.0, 0.0), NOTE);
        }
        Entry::Separator => {
            let line = Rect::new(row.x, row.y + 4.0, row.w, 1.0);
            return frame.canvas.fill(line, theme::LINE);
        }
        Entry::Item { label, detail, .. } => (label, detail, entry.selectable()),
        Entry::Submenu { label, detail, .. } => (label, detail, entry.selectable()),
    };
    if current && enabled {
        frame
            .canvas
            .fill_round(row.inset(PADDING, 0.0), 6.0, theme::RAISED);
    }
    let mut inner = row.inset(12.0, 0.0);
    let mark = inner.take_left(22.0);
    let arrow = inner.take_right(18.0);
    match entry {
        Entry::Item {
            checked, action, ..
        } => {
            if let Some(action) = action {
                frame.click(row, action.clone());
            }
            if *checked {
                let place = Rect { w: 16.0, ..mark }.center(16.0, 16.0);
                frame.canvas.icon(Icon::Check, place, theme::ACCENT, false);
            }
        }
        _ => frame.canvas.icon(
            Icon::ChevronRight,
            arrow.center(16.0, 16.0),
            theme::MUTED,
            false,
        ),
    }
    let muted = Style {
        color: theme::MUTED,
        ..LABEL
    };
    if !detail.is_empty() {
        let width = frame.canvas.gfx.measure(detail, &LABEL, f32::MAX).0;
        let place = inner.take_right(width + 2.0);
        frame.canvas.label(detail, place, fade(enabled, muted));
    }
    frame.canvas.label(label, inner, fade(enabled, LABEL));
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (f32, f32) = (1000.0, 600.0);

    #[test]
    fn menus_stay_inside_the_window() {
        let click = Rect::new(990.0, 590.0, 0.0, 0.0);
        let rect = place_menu(click, (200.0, 300.0), WINDOW, false);
        assert!(rect.right() <= WINDOW.0 && rect.bottom() <= WINDOW.1);
        let tall = place_menu(click, (200.0, 3000.0), WINDOW, false);
        assert_eq!((tall.y, tall.h), (MARGIN, 584.0));
    }

    #[test]
    fn submenus_change_sides_when_there_is_no_room() {
        let parent = Rect::new(700.0, 100.0, 200.0, ROW);
        let rect = place_menu(parent, (200.0, 100.0), WINDOW, true);
        assert!(rect.right() <= parent.x + 2.0);
        let left = Rect::new(100.0, 100.0, 200.0, ROW);
        assert!(place_menu(left, (200.0, 100.0), WINDOW, true).x >= left.right() - 2.0);
    }

    #[test]
    fn lists_open_upwards_at_the_bottom() {
        let button = Rect::new(100.0, 560.0, 36.0, 36.0);
        let rect = place_menu(button, (200.0, 300.0), WINDOW, false);
        assert!(rect.bottom() <= button.y);
    }
}
