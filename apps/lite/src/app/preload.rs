//! Episodes that are loaded before they are played.

use super::browse::Page;
use super::{App, PaneId};
use crate::settings;
use crate::ui::Timer;

const REFRESH: u32 = 2000;

impl App {
    /// Tells the preloader who is signed in.
    pub fn preload_for_session(&mut self) {
        self.preloader.set_client(self.session.client().cloned());
    }

    /// Tells the preloader what the settings say. Does nothing when nothing has changed.
    pub fn configure_preload(&self) {
        let settings = self.settings();
        // Only the original can be loaded early. With a limit, the server converts while
        // the film plays.
        let count = if settings.max_bitrate.is_none() {
            settings.preload_episodes
        } else {
            0
        };
        let limit = settings.preload_gigabytes * settings::GIGABYTE;
        self.preloader.configure(limit, count);
    }

    /// Reads the state for the page that shows it, and again a little later.
    pub fn refresh_preload(&mut self) {
        let shown = match self.browse.as_ref().map(|browse| &browse.page) {
            Some(Page::Settings) => true,
            Some(Page::Item(detail)) => !detail.seasons.is_empty(),
            _ => false,
        };
        if !shown || self.film_here().is_some() {
            return self.window.stop_timer(Timer::Preload);
        }
        let status = self.preloader.status();
        if status != self.preload {
            self.preload = status;
            self.redraw_pane(PaneId::Page);
        }
        self.window.set_timer(Timer::Preload, REFRESH);
    }

    /// Whether the usual version of a title is here completely.
    pub fn has_film(&self, item: &str) -> bool {
        let films = self.preloader.status().films;
        films.iter().any(|film| film.done && film.item_id == item)
    }

    pub fn load_season(&mut self) {
        let Some(detail) = self.detail() else { return };
        let (Some(item), Some(season)) = (detail.item.ready(), detail.seasons.get(detail.season))
        else {
            return;
        };
        let (series, season) = (item.item.id.clone(), season.id.clone());
        self.preloader.load_season(&series, &season);
        self.refresh_preload();
    }

    pub fn remove_season(&mut self) {
        let Some(detail) = self.detail() else { return };
        let Some(season) = detail.seasons.get(detail.season).map(|s| s.id.clone()) else {
            return;
        };
        self.preloader.remove_season(&season);
        self.refresh_preload();
    }

    pub fn clear_preloaded(&mut self) {
        self.preloader.clear();
        self.refresh_preload();
    }
}
