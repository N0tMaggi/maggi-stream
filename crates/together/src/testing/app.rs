//! An app around the real [`Together`]: a player that runs by itself and opens what it is
//! asked to.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use maggi_jellyfin::Client;

use super::film::{Behaviour, TestFilm};
use crate::events::lock;
use crate::{Event, FilmStatus, Together};

struct Player {
    started: Instant,
    how: Behaviour,
    film: Option<(String, TestFilm, FilmStatus)>,
    events: Vec<Event>,
    running: bool,
}

pub struct App {
    pub together: Together,
    player: Arc<Mutex<Player>>,
}

impl App {
    pub fn new(client: Client, how: Behaviour) -> Self {
        let player = Arc::new(Mutex::new(Player {
            started: Instant::now(),
            how,
            film: None,
            events: Vec::new(),
            running: true,
        }));
        let heard = Arc::clone(&player);
        let (to_opener, opener) = std::sync::mpsc::channel();
        let together = Together::new(move |event| {
            if let Event::Open {
                item_id,
                start_seconds,
            } = &event
            {
                let _ = to_opener.send((item_id.clone(), *start_seconds));
            }
            lock(&heard).events.push(event);
        });
        together.set_client(Some(client));
        let (run, to) = (Arc::clone(&player), together.clone());
        thread::spawn(move || {
            while lock(&run).running {
                while let Ok((item, start)) = opener.try_recv() {
                    open(&run, &to, &item, start);
                }
                let changed = {
                    let mut player = lock(&run);
                    let now = player.started.elapsed().as_secs_f64();
                    player.film.as_mut().and_then(|(_, film, known)| {
                        film.advance(now);
                        let status = film.status();
                        (std::mem::replace(known, status) != status).then_some(status)
                    })
                };
                if let Some(status) = changed {
                    to.film_changed(status);
                }
                thread::sleep(Duration::from_millis(1));
            }
        });
        Self { together, player }
    }

    pub fn open(&self, item: &str, start: f64) {
        open(&self.player, &self.together, item, start);
    }

    pub fn close(&self) {
        lock(&self.player).film = None;
        self.together.detach();
    }

    pub fn film(&self) -> Option<TestFilm> {
        lock(&self.player).film.as_ref().map(|film| film.1.clone())
    }

    pub fn item(&self) -> Option<String> {
        lock(&self.player).film.as_ref().map(|film| film.0.clone())
    }

    pub fn is(&self, status: FilmStatus) -> bool {
        self.film().is_some_and(|film| film.status() == status)
    }

    pub fn events(&self) -> Vec<Event> {
        lock(&self.player).events.clone()
    }
}

impl Drop for App {
    fn drop(&mut self) {
        lock(&self.player).running = false;
    }
}

fn open(player: &Mutex<Player>, together: &Together, item: &str, start: f64) {
    let film = {
        let mut player = lock(player);
        let now = player.started.elapsed().as_secs_f64();
        let film = TestFilm::new(now, start, player.how.clone());
        player.film = Some((item.into(), film.clone(), FilmStatus::Loading));
        film
    };
    together.attach(item, Arc::new(film));
}

/// How many seconds the films are apart. Measured several times, because the threads that
/// move them take turns.
pub fn apart(one: &App, other: &App) -> f64 {
    let mut all: Vec<f64> = (0..21)
        .map(|_| {
            thread::sleep(Duration::from_millis(7));
            let at = |app: &App| app.film().map_or(f64::INFINITY, |film| film.at());
            at(one) - at(other)
        })
        .collect();
    all.sort_by(f64::total_cmp);
    all[all.len() / 2].abs()
}
