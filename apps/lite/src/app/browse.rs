//! Where the user is and what has been loaded for it.

use std::cell::Cell;
use std::collections::HashMap;

use maggi_jellyfin::{
    Client, Error, ItemKind, ItemQuery, Library, LibraryKind, MediaItem, MediaItemDetails,
    Page as Part, SortBy,
};

use super::App;
use crate::text::server_error;
use crate::ui::{ScrollId, Timer};

const ROW_ITEMS: u32 = 16;
const SEARCH_ITEMS: u32 = 60;
/// Titles per request in a library.
pub const CHUNK: u32 = 60;
/// Parts of a library that stay in memory.
const MAX_CHUNKS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    Home,
    Library(String),
    Item(String),
    Search(String),
    Together,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Load<T> {
    #[default]
    Pending,
    Ready(T),
    Failed(String),
}

impl<T> Load<T> {
    pub fn ready(&self) -> Option<&T> {
        match self {
            Self::Ready(value) => Some(value),
            _ => None,
        }
    }
}

pub struct Browse {
    pub libraries: Load<Vec<Library>>,
    pub route: Route,
    pub page: Page,
    /// Answers for another page are recognised by this number.
    page_id: u64,
    history: Vec<(Route, f32)>,
}

pub enum Page {
    /// Nothing is kept while a film plays.
    Released,
    Home(Home),
    Library(Grid),
    Item(Box<Detail>),
    Search(Load<Vec<MediaItem>>),
    Together,
    Settings,
}

#[derive(Default)]
pub struct Home {
    pub resume: Load<Vec<MediaItem>>,
    pub next_up: Load<Vec<MediaItem>>,
    /// In the order of the libraries.
    pub latest: Vec<Load<Vec<MediaItem>>>,
}

/// A library of any size, of which only the parts around the view are loaded.
pub struct Grid {
    pub sort: SortBy,
    pub unplayed: bool,
    pub favorites: bool,
    pub total: Option<u32>,
    pub chunks: HashMap<u32, Load<Vec<MediaItem>>>,
    /// First and last title that the last paint has shown.
    pub seen: Cell<(u32, u32)>,
}

impl Grid {
    fn new() -> Self {
        Self {
            sort: SortBy::Name,
            unplayed: false,
            favorites: false,
            total: None,
            chunks: HashMap::new(),
            seen: Cell::new((0, 0)),
        }
    }

    pub fn item(&self, index: u32) -> Option<&MediaItem> {
        self.chunks
            .get(&(index / CHUNK))?
            .ready()?
            .get((index % CHUNK) as usize)
    }

    pub fn error(&self) -> Option<&str> {
        self.chunks.values().find_map(|chunk| match chunk {
            Load::Failed(message) => Some(message.as_str()),
            _ => None,
        })
    }

    /// Chunks that are on screen and not there yet. Makes room for them.
    fn missing(&mut self) -> Vec<u32> {
        let (first, last) = self.seen.get();
        let end = self.total.unwrap_or(1).max(1) - 1;
        let shown = first.min(end) / CHUNK..=last.min(end) / CHUNK;
        while self.chunks.len() > MAX_CHUNKS {
            let distance = |chunk: u32| chunk.abs_diff(*shown.start());
            let farthest = self.chunks.keys().copied().max_by_key(|c| distance(*c));
            match farthest.filter(|chunk| !shown.contains(chunk)) {
                Some(chunk) => self.chunks.remove(&chunk),
                None => break,
            };
        }
        shown.filter(|c| !self.chunks.contains_key(c)).collect()
    }
}

#[derive(Default)]
pub struct Detail {
    pub item: Load<MediaItemDetails>,
    pub version: usize,
    pub seasons: Vec<MediaItem>,
    pub season: usize,
    pub episodes: Load<Vec<MediaItem>>,
    pub similar: Vec<MediaItem>,
}

impl Detail {
    /// The first episode of the season that has not been finished.
    pub fn next_episode(&self) -> Option<&MediaItem> {
        let episodes = self.episodes.ready()?;
        episodes.iter().find(|e| !e.played).or(episodes.first())
    }
}

impl App {
    /// Starts at home after signing in.
    pub fn open_browse(&mut self) {
        let Some(client) = self.session.client().cloned() else {
            return;
        };
        self.images.open(client.clone(), self.remote.clone());
        self.browse = Some(Browse {
            libraries: Load::Pending,
            route: Route::Home,
            page: Page::Released,
            page_id: 0,
            history: Vec::new(),
        });
        self.load_page(0.0);
        self.remote.run(
            {
                let client = client.clone();
                move || client.server_info()
            },
            |app, info| {
                if let Ok(info) = info {
                    app.server_name = info.name;
                    app.redraw();
                }
            },
        );
        self.load_libraries();
    }

    fn load_libraries(&mut self) {
        self.request(
            |client| client.libraries(),
            |app, libraries| {
                if let Some(browse) = &mut app.browse {
                    browse.libraries = libraries;
                    app.load_latest();
                }
            },
        );
    }

    /// Runs a request for the current page. The answer is dropped if the user
    /// has gone somewhere else meanwhile.
    pub fn request<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(&Client) -> maggi_jellyfin::Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, Load<T>) + Send + 'static,
    ) {
        let (Some(client), Some(browse)) = (self.session.client().cloned(), &self.browse) else {
            return;
        };
        let page = browse.page_id;
        self.remote.run(
            move || work(&client),
            move |app, answer| {
                if app.browse.as_ref().is_none_or(|b| b.page_id != page) {
                    return;
                }
                let answer = match answer {
                    Ok(value) => Load::Ready(value),
                    Err(Error::Unauthorized) => return app.session_ended(),
                    Err(error) => Load::Failed(server_error(app.text, &error)),
                };
                done(app, answer);
                app.redraw();
            },
        );
    }

    pub fn navigate(&mut self, route: Route) {
        let scroll = self.scrolls.get(ScrollId::Page).goal;
        let Some(browse) = &mut self.browse else {
            return;
        };
        if browse.route == route {
            return;
        }
        // Typing in the search field is one step, not one per letter.
        let still_searching = matches!(
            (&browse.route, &route),
            (Route::Search(_), Route::Search(_))
        );
        let before = std::mem::replace(&mut browse.route, route);
        if !still_searching {
            browse.history.push((before, scroll));
        }
        self.load_page(0.0);
    }

    pub fn go_back(&mut self) {
        let Some(browse) = &mut self.browse else {
            return;
        };
        if let Some((route, scroll)) = browse.history.pop() {
            browse.route = route;
            self.load_page(scroll);
        }
    }

    pub fn can_go_back(&self) -> bool {
        self.browse.as_ref().is_some_and(|b| !b.history.is_empty())
    }

    /// Loads the current route anew and keeps the place on the page.
    pub fn reload(&mut self) {
        let failed = |browse: &Browse| matches!(browse.libraries, Load::Failed(_));
        let libraries = self.browse.as_ref().is_some_and(failed);
        self.load_page(self.scrolls.get(ScrollId::Page).goal);
        if libraries {
            self.load_libraries();
        }
    }

    /// After the player, unless the user has gone somewhere else already.
    pub fn show_page_again(&mut self) {
        let released = |browse: &Browse| matches!(browse.page, Page::Released);
        if self.film_here().is_none()
            && !self.quitting
            && self.browse.as_ref().is_some_and(released)
        {
            self.reload();
        }
    }

    /// Frees everything about the current page.
    pub fn release_page(&mut self) {
        if let Some(browse) = &mut self.browse {
            browse.page_id += 1;
            browse.page = Page::Released;
        }
    }

    fn load_page(&mut self, scroll: f32) {
        self.focus = None;
        self.scrolls.forget_page();
        self.scrolls.jump(ScrollId::Page, scroll);
        let Some(browse) = &mut self.browse else {
            return;
        };
        browse.page_id += 1;
        let route = browse.route.clone();
        browse.page = match route {
            Route::Home => Page::Home(Home::default()),
            Route::Library(_) => Page::Library(Grid::new()),
            Route::Item(_) => Page::Item(Box::default()),
            Route::Search(_) => Page::Search(Load::Pending),
            Route::Together => Page::Together,
            Route::Settings => Page::Settings,
        };
        match route {
            Route::Home => {
                self.request(
                    |client| client.resume(ROW_ITEMS),
                    |app, items| {
                        if let Some(home) = app.home() {
                            home.resume = items;
                        }
                    },
                );
                self.request(
                    |client| client.next_up(ROW_ITEMS),
                    |app, items| {
                        if let Some(home) = app.home() {
                            home.next_up = items;
                        }
                    },
                );
                self.load_latest();
            }
            Route::Library(_) => self.load_chunks(),
            Route::Item(id) => self.load_item(id),
            Route::Search(text) => {
                if text.is_empty() {
                    self.show_found(Load::Ready(Vec::new()));
                } else {
                    self.request(
                        move |client| client.search(&text, SEARCH_ITEMS),
                        Self::show_found,
                    );
                }
            }
            Route::Together => self.open_groups(),
            Route::Settings => self.refresh_preload(),
        }
        self.redraw();
    }

    fn show_found(&mut self, found: Load<Vec<MediaItem>>) {
        if let Some(Browse {
            page: Page::Search(items),
            ..
        }) = &mut self.browse
        {
            *items = found;
        }
    }

    fn home(&mut self) -> Option<&mut Home> {
        match &mut self.browse.as_mut()?.page {
            Page::Home(home) => Some(home),
            _ => None,
        }
    }

    fn load_latest(&mut self) {
        let Some(browse) = &mut self.browse else {
            return;
        };
        let (Page::Home(home), Load::Ready(libraries)) = (&mut browse.page, &browse.libraries)
        else {
            return;
        };
        home.latest = libraries.iter().map(|_| Load::Pending).collect();
        let ids: Vec<String> = libraries.iter().map(|l| l.id.clone()).collect();
        for (index, id) in ids.into_iter().enumerate() {
            self.request(
                move |client| client.latest(&id, ROW_ITEMS),
                move |app, items| {
                    if let Some(row) = app.home().and_then(|home| home.latest.get_mut(index)) {
                        *row = items;
                    }
                },
            );
        }
    }

    pub fn grid(&mut self) -> Option<&mut Grid> {
        match &mut self.browse.as_mut()?.page {
            Page::Library(grid) => Some(grid),
            _ => None,
        }
    }

    /// Changes sorting or filters and starts at the top.
    pub fn change_grid(&mut self, change: impl FnOnce(&mut Grid)) {
        let Some(browse) = &mut self.browse else {
            return;
        };
        let Page::Library(grid) = &mut browse.page else {
            return;
        };
        browse.page_id += 1;
        change(grid);
        grid.total = None;
        grid.chunks.clear();
        grid.seen.set((0, 0));
        self.scrolls.jump(ScrollId::Page, 0.0);
        self.load_chunks();
        self.redraw();
    }

    /// Requests the parts of the library that the last paint has missed.
    pub fn load_chunks(&mut self) {
        let Some(browse) = &mut self.browse else {
            return;
        };
        let (Page::Library(grid), Route::Library(id)) = (&mut browse.page, &browse.route) else {
            return;
        };
        let kind = browse
            .libraries
            .ready()
            .and_then(|all| all.iter().find(|library| library.id == *id))
            .map(|library| library.kind);
        let query = ItemQuery {
            library_id: Some(id.clone()),
            kinds: match kind {
                Some(LibraryKind::Movies) => vec![ItemKind::Movie],
                Some(LibraryKind::Series) => vec![ItemKind::Series],
                _ => Vec::new(),
            },
            favorite: grid.favorites.then_some(true),
            unplayed: grid.unplayed.then_some(true),
            sort: Some(grid.sort),
            descending: grid.sort != SortBy::Name,
            limit: Some(CHUNK),
            ..Default::default()
        };
        let missing = grid.missing();
        for chunk in &missing {
            grid.chunks.insert(*chunk, Load::Pending);
        }
        for chunk in missing {
            let query = ItemQuery {
                offset: Some(chunk * CHUNK),
                ..query.clone()
            };
            self.request(
                move |client| client.items(&query),
                move |app, part: Load<Part<MediaItem>>| {
                    let Some(grid) = app.grid() else { return };
                    let items = match part {
                        Load::Ready(part) => {
                            grid.total = Some(part.total);
                            Load::Ready(part.items)
                        }
                        Load::Failed(message) => Load::Failed(message),
                        Load::Pending => return,
                    };
                    grid.chunks.insert(chunk, items);
                },
            );
        }
    }

    pub fn detail(&mut self) -> Option<&mut Detail> {
        match &mut self.browse.as_mut()?.page {
            Page::Item(detail) => Some(detail),
            _ => None,
        }
    }

    fn load_item(&mut self, id: String) {
        let similar = id.clone();
        self.request(
            move |client| client.item(&id),
            |app, item| {
                let series = item
                    .ready()
                    .filter(|details| details.item.kind == ItemKind::Series)
                    .map(|details| details.item.id.clone());
                if let Some(detail) = app.detail() {
                    detail.item = item;
                }
                if let Some(series) = series {
                    app.load_seasons(series);
                }
            },
        );
        self.request(
            move |client| client.similar(&similar, ROW_ITEMS),
            |app, items| {
                if let (Some(detail), Load::Ready(items)) = (app.detail(), items) {
                    detail.similar = items;
                }
            },
        );
    }

    fn load_seasons(&mut self, series: String) {
        self.request(
            move |client| client.seasons(&series),
            |app, seasons| {
                let Some(detail) = app.detail() else { return };
                match seasons {
                    Load::Ready(seasons) => {
                        // Specials come first in the list, but nobody starts there.
                        let start = seasons
                            .iter()
                            .position(|s| !s.played && s.season_number != Some(0));
                        detail.seasons = seasons;
                        app.select_season(start.unwrap_or(0));
                        app.refresh_preload();
                    }
                    Load::Failed(message) => detail.episodes = Load::Failed(message),
                    Load::Pending => {}
                }
            },
        );
    }

    pub fn select_season(&mut self, index: usize) {
        let Some(detail) = self.detail() else { return };
        detail.season = index;
        let season = detail
            .seasons
            .get(index)
            .and_then(|s| Some((s.series_id.clone()?, s.id.clone())));
        let Some((series, season)) = season else {
            detail.episodes = Load::Ready(Vec::new());
            return;
        };
        detail.episodes = Load::Pending;
        self.request(
            move |client| client.episodes(&series, &season),
            move |app, episodes| {
                if let Some(detail) = app.detail().filter(|detail| detail.season == index) {
                    detail.episodes = episodes;
                }
            },
        );
        self.redraw();
    }

    /// Shows the new state at once and goes back if the server refuses.
    pub fn toggle_flag(&mut self, flag: Flag) {
        let Some(Load::Ready(details)) = self.detail().map(|detail| &mut detail.item) else {
            return;
        };
        let on = !*flag.of(&mut details.item);
        *flag.of(&mut details.item) = on;
        let id = details.item.id.clone();
        self.request(
            move |client| match flag {
                Flag::Favorite => client.set_favorite(&id, on),
                Flag::Played => client.set_played(&id, on),
            },
            move |app, result| {
                if let (Load::Failed(_), Some(detail)) = (result, app.detail())
                    && let Load::Ready(details) = &mut detail.item
                {
                    *flag.of(&mut details.item) = !on;
                    app.notice = Some(app.text.change_not_saved);
                }
            },
        );
        self.redraw();
    }

    /// Waits until the user stops typing.
    pub fn search_changed(&self) {
        self.window.set_timer(Timer::Search, 300);
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Flag {
    Favorite,
    Played,
}

impl Flag {
    fn of(self, item: &mut MediaItem) -> &mut bool {
        match self {
            Self::Favorite => &mut item.favorite,
            Self::Played => &mut item.played,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_loads_what_is_on_screen() {
        let mut grid = Grid::new();
        assert_eq!(grid.missing(), [0]);
        grid.total = Some(1000);
        grid.seen.set((50, 70));
        assert_eq!(grid.missing(), [0, 1]);
        grid.chunks.insert(0, Load::Pending);
        assert_eq!(grid.missing(), [1]);
    }

    #[test]
    fn a_library_forgets_what_is_far_away() {
        let mut grid = Grid::new();
        grid.total = Some(10_000);
        for chunk in 0..20 {
            grid.chunks.insert(chunk, Load::Ready(Vec::new()));
        }
        grid.seen.set((19 * CHUNK, 19 * CHUNK + 10));
        assert!(grid.missing().is_empty());
        assert_eq!(grid.chunks.len(), MAX_CHUNKS);
        assert!(grid.chunks.contains_key(&19) && !grid.chunks.contains_key(&0));
    }

    #[test]
    fn the_end_of_a_library_is_respected() {
        let mut grid = Grid::new();
        grid.total = Some(61);
        grid.seen.set((0, 500));
        assert_eq!(grid.missing(), [0, 1]);
    }
}
