//! Carries out actions.

use maggi_mpv::enhance::ControlKind;
use serde_json::Value;

use super::browse::{Flag, Route};
use super::together::LEAVE_PATIENCE;
use super::{Action, App, PlayerAction, Slider};
use crate::menu::OpenMenu;
use crate::picture;
use crate::text::Language;
use crate::ui::{Field, ScrollId, Timer};

/// How long closing may take before mpv is left to the system.
const QUIT_PATIENCE: u32 = 4000;

impl App {
    pub fn perform(&mut self, action: Action) {
        if !matches!(action, Action::OpenMenu(..)) {
            self.menus.clear();
        }
        match action {
            Action::Minimize => self.window.minimize(),
            Action::Maximize => self.window.toggle_maximized(),
            Action::Close => self.quit(),

            Action::FocusField(field) => self.fields.focus(field),
            Action::Connect => self.connect(),
            Action::SignIn => self.sign_in(),
            Action::ChangeServer => self.change_server(),
            Action::SignOut => self.sign_out(),

            Action::DismissNotice => {
                if self.notice.take().is_none() {
                    self.dismiss_update();
                }
            }
            Action::CheckUpdates => self.check_updates(),
            Action::OpenDownload => self.open_download_page(),
            Action::StartUpdate => self.start_update(),
            Action::CancelUpdate => self.cancel_update(),
            Action::InstallUpdate => self.install_update(),
            Action::ToggleUpdates => {
                self.change_settings(|s| s.check_updates = !s.check_updates);
            }

            Action::Open(route) => self.navigate(route),
            Action::Back if self.film_here().is_some() => self.leave_player(),
            Action::Back => self.go_back(),
            Action::Reload => self.reload(),
            Action::ScrollRow(row, distance) => self.scrolls.by(ScrollId::Row(row), distance),
            Action::SelectSeason(index) => self.select_season(index),
            Action::SelectVersion(index) => {
                if let Some(detail) = self.detail() {
                    detail.version = index;
                }
            }
            Action::Sort(sort) => self.change_grid(|grid| grid.sort = sort),
            Action::ToggleUnplayed => self.change_grid(|grid| grid.unplayed = !grid.unplayed),
            Action::ToggleFavorites => self.change_grid(|grid| grid.favorites = !grid.favorites),
            Action::ToggleFavorite => self.toggle_flag(Flag::Favorite),
            Action::TogglePlayed => self.toggle_flag(Flag::Played),

            Action::OpenMenu(menu, anchor) => {
                // A second click on the same button closes the menu again.
                let same = self.menus.first().is_some_and(|open| open.menu == menu);
                self.menus.clear();
                if !same {
                    self.scrolls.forget(ScrollId::Menu(0));
                    self.menus.push(OpenMenu::new(menu, anchor));
                }
            }

            Action::Play { item, start } => self.play(item, start),
            Action::Player(action) => self.player_action(action),
            Action::Group(action) => self.group_action(action),

            Action::Preset(id) => self.change_picture(|p| p.apply_preset(id)),
            Action::SetControl(key, value) => self.change_picture(|p| p.set(key, value)),
            Action::ResetPicture => self.change_picture(|p| *p = Default::default()),
            Action::Explain(key) => {
                self.explained = (self.explained != Some(key)).then_some(key);
            }

            Action::SetLanguage(language) => {
                self.text = language.unwrap_or_else(Language::of_system).text();
                self.change_settings(|s| s.language = language);
            }
            Action::ToggleAutoplay => {
                self.change_settings(|s| s.autoplay_next = !s.autoplay_next);
            }
            Action::SetAudioLanguage(code) => {
                self.change_settings(|s| s.audio_language = code.map(str::to_owned));
            }
            Action::SetSubtitles(choice) => {
                self.change_settings(|s| s.subtitle_language = choice);
            }
            Action::SetQuality(limit) => self.change_settings(|s| s.max_bitrate = limit),

            Action::SetPreloadEpisodes(count) => {
                self.change_settings(|s| s.preload_episodes = count);
            }
            Action::SetPreloadSpace(size) => {
                self.change_settings(|s| s.preload_gigabytes = size);
            }
            Action::ClearPreloaded => self.clear_preloaded(),
            Action::LoadSeason => self.load_season(),
            Action::RemoveSeason => self.remove_season(),
        }
        self.redraw();
    }

    pub fn change_picture(&mut self, change: impl FnOnce(&mut crate::settings::Picture)) {
        self.change_settings(|settings| change(&mut settings.picture));
        self.apply_picture();
    }

    /// `fraction` of the track. `done` is false while the button is held.
    pub fn slide(&mut self, slider: Slider, fraction: f32, done: bool) {
        match slider {
            Slider::Seek => self.scrub(fraction, done),
            Slider::Volume => {
                let volume = (f64::from(fraction) * 100.0).round() / 100.0;
                self.set_volume(volume, false);
            }
            Slider::Control(key) => {
                let Some(control) = picture::control(key) else {
                    return;
                };
                if let ControlKind::Range { min, max, step, .. } = control.kind {
                    let value = picture::snap(min, max, step, f64::from(fraction));
                    self.change_picture(|p| p.set(key, Value::from(value)));
                }
            }
            Slider::Split => self.set_split(fraction),
            Slider::Scroll(id) => {
                let max = self.scrolls.get(id).max;
                self.scrolls.jump(id, max * fraction);
                self.redraw();
            }
        }
    }

    /// Arrow keys on a slider.
    pub fn nudge_slider(&mut self, slider: Slider, direction: f64) {
        match slider {
            Slider::Volume => {
                self.perform(Action::Player(PlayerAction::Louder(direction * 0.05)));
            }
            Slider::Control(key) => {
                let Some(control) = picture::control(key) else {
                    return;
                };
                let current = &picture::values(&self.settings().picture.values)[key];
                if let (ControlKind::Range { step, .. }, Some(value)) =
                    (control.kind, current.as_f64())
                {
                    let value = Value::from(value + step * direction);
                    self.change_picture(|p| p.set(key, value));
                }
            }
            Slider::Split => {
                let split = self.player.as_ref().map_or(0.5, |player| player.split);
                self.set_split((split as f32 + 0.02 * direction as f32).clamp(0.0, 1.0));
            }
            Slider::Seek | Slider::Scroll(_) => {}
        }
    }

    pub fn search(&mut self) {
        self.window.stop_timer(Timer::Search);
        let text = self.fields.text(Field::Search).trim().to_owned();
        let on_search = self
            .browse
            .as_ref()
            .is_some_and(|browse| matches!(browse.route, Route::Search(_)));
        if !text.is_empty() || on_search {
            self.navigate(Route::Search(text));
        }
    }

    /// Ends mpv and the reports to the server first. The window is hidden
    /// meanwhile, so it looks immediate.
    pub fn quit(&mut self) {
        if std::mem::replace(&mut self.quitting, true) {
            return;
        }
        self.window.hide();
        self.close_player();
        self.end_together();
        // Nobody sees the window any more, so it may wait here.
        self.together.engine().close(LEAVE_PATIENCE);
        // Nothing sensible is left to do about a failure.
        let _ = self.store.save();
        self.images.clear();
        self.window.set_timer(Timer::Quit, QUIT_PATIENCE);
        self.finish_quitting();
    }

    pub fn finish_quitting(&mut self) {
        if self.quitting && self.closing.is_empty() && self.reporters == 0 {
            self.window.destroy();
        }
    }
}
