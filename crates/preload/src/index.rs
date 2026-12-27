//! What is kept, in `index.json` next to the files.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use maggi_jellyfin::MediaItem;
use serde::{Deserialize, Serialize};

use crate::{Film, Problem, Shared, State};

const INDEX: &str = "index.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// Names the file. Grows, so the smallest one is the oldest.
    pub id: u64,
    pub server: String,
    pub item_id: String,
    pub season_id: String,
    pub title: String,
    /// Empty until it is this one's turn.
    pub version_id: String,
    /// Bytes of the whole file, 0 while unknown.
    pub size: u64,
    /// The size in the library of the server. Another one there means another file.
    pub listed: Option<u64>,
    pub done: bool,
    /// Asked for by hand, so it does not have to make room for others.
    pub keep: bool,
    pub played_before: bool,
    pub opened: bool,
    /// Bytes on the disk.
    #[serde(skip)]
    pub stored: u64,
}

impl Entry {
    pub fn new(server: &str, item: &MediaItem) -> Self {
        Self {
            server: server.to_owned(),
            item_id: item.id.clone(),
            season_id: item.season_id.clone().unwrap_or_default(),
            title: item.title.clone(),
            played_before: item.played,
            ..Self::default()
        }
    }

    pub fn file(&self) -> String {
        format!("{}.{}", self.id, if self.done { "film" } else { "part" })
    }

    pub fn is(&self, server: &str, item: &str, version: &str) -> bool {
        self.server == server && self.item_id == item && self.version_id == version
    }

    pub fn film(&self) -> Film {
        Film {
            item_id: self.item_id.clone(),
            season_id: self.season_id.clone(),
            title: self.title.clone(),
            percent: (self.stored * 100)
                .checked_div(self.size)
                .unwrap_or(0)
                .min(100) as u8,
            done: self.done,
            keep: self.keep,
        }
    }
}

/// Starts with nothing when the list cannot be read.
pub fn load(folder: &Path) -> Vec<Entry> {
    let mut entries: Vec<Entry> = fs::read(folder.join(INDEX))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    for entry in &mut entries {
        entry.stored = fs::metadata(folder.join(entry.file())).map_or(0, |file| file.len());
    }
    entries.retain(|entry| !entry.done || entry.stored == entry.size);
    entries
}

impl Shared {
    /// Stores the list and removes files that are not in it.
    pub fn save(&self, state: &mut State) {
        let store = || {
            fs::create_dir_all(&self.folder)?;
            let new = self.folder.join("index.new");
            fs::write(&new, serde_json::to_vec(&state.entries)?)?;
            fs::rename(new, self.folder.join(INDEX))
        };
        if store().is_err() {
            state.problem = Some(Problem::Disk);
            return;
        }
        self.sweep(state);
    }

    /// Files in use stay for the next time.
    pub fn sweep(&self, state: &State) {
        let known: Vec<OsString> = state.entries.iter().map(|e| e.file().into()).collect();
        for file in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = file.file_name();
            let is_ours = Path::new(&name)
                .extension()
                .is_some_and(|extension| extension == "film" || extension == "part");
            if is_ours && !known.contains(&name) {
                let _ = fs::remove_file(file.path());
            }
        }
    }
}
