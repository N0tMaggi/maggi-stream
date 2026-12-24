//! Subtitles for a real film, from the sound to mpv. Needs a gigabyte of model and is
//! therefore left out unless both variables are set:
//!
//! - `MAGGI_CAPTIONS_MODEL`: folder with the files listed in `src/model.rs`
//! - `MAGGI_CAPTIONS_FILM`: a film or sound file with English speech
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    if std::env::args().nth(1).as_deref() == Some(maggi_captions::WORKER_ARGUMENT) {
        if let Err(error) = maggi_captions::run_worker() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    let variable = |name| std::env::var_os(name).map(std::path::PathBuf::from);
    match (
        variable("MAGGI_CAPTIONS_MODEL"),
        variable("MAGGI_CAPTIONS_FILM"),
    ) {
        (Some(model), Some(film)) => film::subtitles_run_ahead_of_the_film(model, &film),
        _ => println!("left out: no model and film given"),
    }
}

#[cfg(windows)]
mod film {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use maggi_captions::{Captions, Event, Film, Language, Model};
    use maggi_mpv::{LoadRequest, MpvConfig, Player};
    use serde_json::json;

    fn wait(what: &str, limit: Duration, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < limit, "{what} took too long");
            thread::sleep(Duration::from_millis(50));
        }
        println!("{what} after {:.1} s", start.elapsed().as_secs_f64());
    }

    pub fn subtitles_run_ahead_of_the_film(model: PathBuf, film: &Path) {
        let mpv = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/desktop/src-tauri/binaries/mpv.exe");
        let folder = std::env::temp_dir().join(format!("maggi-film-{}", std::process::id()));
        let cache = folder.join("mpv");
        let mut config = MpvConfig::new(&mpv, &cache);
        config.extra = ["--vo=null", "--ao=null", "--force-window=no"]
            .map(str::to_owned)
            .into();
        let player = Arc::new(Player::start(&config, false, |_| ()).unwrap());
        let url = film.to_str().unwrap().to_owned();
        player
            .load(LoadRequest {
                url: url.clone(),
                start_seconds: 20.0,
                ..LoadRequest::default()
            })
            .unwrap();
        wait("the film", Duration::from_secs(10), || {
            player.state().duration_seconds > 0.0
        });

        let model = Model::new(model);
        assert!(model.is_installed());
        let start = |spoken| {
            let events = Arc::new(Mutex::new(Vec::new()));
            let seen = Arc::clone(&events);
            let captions = Captions::start(
                Film {
                    name: "film".into(),
                    url: url.clone(),
                    headers: BTreeMap::new(),
                    audio: None,
                    center: true,
                    spoken,
                    duration: player.state().duration_seconds,
                },
                Language::De,
                &model,
                &folder.join("captions"),
                (mpv.clone(), cache.clone()),
                Arc::clone(&player),
                move |event| seen.lock().unwrap().push(event),
            )
            .unwrap();
            (captions, events)
        };
        let ready =
            |events: &Mutex<Vec<Event>>| events.lock().unwrap().last() == Some(&Event::Ready);
        let shows = || {
            let text = player.mpv().get("sub-text").unwrap_or_default();
            text.as_str().is_some_and(|text| !text.is_empty())
        };

        // The language is left open on purpose.
        let (captions, events) = start(None);
        wait("the first subtitles", Duration::from_secs(20), || {
            ready(&events)
        });
        wait("a visible subtitle", Duration::from_secs(20), shows);
        println!("{}", player.mpv().get("sub-text").unwrap());

        player.seek(380.0).unwrap();
        wait("the jump", Duration::from_secs(5), || {
            player.state().position_seconds > 379.0
        });
        thread::sleep(Duration::from_millis(600));
        wait("subtitles after a jump", Duration::from_secs(20), || {
            ready(&events)
        });
        wait("a visible subtitle", Duration::from_secs(20), shows);
        println!("{}", player.mpv().get("sub-text").unwrap());
        drop(captions);
        let external = |name: &str| {
            let tracks = player.mpv().get("track-list").unwrap();
            tracks
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t[name] == json!(true))
        };
        assert!(!external("external"), "the subtitles are still there");
        assert!(!events.lock().unwrap().contains(&Event::Failed));

        // The second time they are there at once.
        player.seek(382.0).unwrap();
        let (captions, events) = start(Some(Language::En));
        wait("known subtitles", Duration::from_secs(2), || ready(&events));
        let saved = std::fs::read_dir(folder.join("captions")).unwrap().count();
        assert_eq!(saved, 2, "one script and the file for mpv");
        drop(captions);
        drop(player);
        std::fs::remove_dir_all(&folder).unwrap();
        println!("ok");
    }
}
