//! Finished subtitles, so that nobody has to wait for them a second time.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::cues::Cue;
use crate::model::Model;
use crate::progress::Progress;

/// Films to remember. One takes about 100 KB.
const MOST: usize = 300;
const EXTENSION: &str = "json";

/// Everything known about one film in one language.
#[derive(Debug, Default)]
pub struct Script {
    pub progress: Progress,
    /// In order.
    cues: Vec<Cue>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    covered: Vec<(f64, f64)>,
    cues: Vec<Cue>,
}

impl Script {
    pub fn add(&mut self, from: f64, to: f64, cues: Vec<Cue>) {
        self.progress.add(from, to);
        self.cues.extend(cues);
        self.cues.sort_by(|a, b| a.from.total_cmp(&b.from));
        for index in 1..self.cues.len() {
            let next = self.cues[index].from;
            let cue = &mut self.cues[index - 1];
            cue.to = cue.to.min(next);
        }
    }

    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }
}

pub struct Store {
    folder: PathBuf,
    file: PathBuf,
}

impl Store {
    /// `film` names film, sound track and language. Only a checksum of it is stored.
    pub fn new(folder: &Path, film: &str) -> Self {
        let mut hash = Sha256::new();
        hash.update(Model::id());
        hash.update(film);
        let name: String = hash
            .finalize()
            .iter()
            .take(16)
            .map(|b| format!("{b:02x}"))
            .collect();
        Self {
            folder: folder.to_owned(),
            file: folder.join(name).with_extension(EXTENSION),
        }
    }

    /// Empty when there is nothing usable.
    pub fn load(&self) -> Script {
        let saved = fs::read(&self.file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok());
        saved.map_or_else(Script::default, |Saved { covered, cues }| Script {
            progress: Progress::new(&covered),
            cues,
        })
    }

    pub fn save(&self, script: &Script) -> io::Result<()> {
        if script.progress.stretches().is_empty() {
            return Ok(());
        }
        fs::create_dir_all(&self.folder)?;
        let saved = serde_json::to_vec(&Saved {
            covered: script.progress.stretches().to_vec(),
            cues: script.cues.clone(),
        })?;
        let new = self.file.with_extension("new");
        fs::write(&new, saved)?;
        fs::rename(&new, &self.file)?;
        self.forget_oldest()
    }

    fn forget_oldest(&self) -> io::Result<()> {
        let mut files: Vec<(SystemTime, PathBuf)> = fs::read_dir(&self.folder)?
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let path = entry.path();
                let ours = path.extension().is_some_and(|e| e == EXTENSION);
                ours.then_some((entry.metadata().ok()?.modified().ok()?, path))
            })
            .collect();
        files.sort_unstable();
        let excess = files.len().saturating_sub(MOST);
        for (_, path) in &files[..excess] {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn cue(from: f64, to: f64) -> Cue {
        Cue {
            from,
            to,
            text: format!("{from}"),
        }
    }

    #[test]
    fn subtitles_stay_in_order_and_apart() {
        let mut script = Script::default();
        script.add(10.0, 20.0, vec![cue(12.0, 21.0)]);
        script.add(0.0, 10.0, vec![cue(3.0, 5.0), cue(9.0, 13.0)]);
        script.add(20.0, 30.0, vec![cue(20.5, 22.0)]);
        assert_eq!(script.progress.next_gap(0.0), 30.0);
        let times: Vec<_> = script.cues().iter().map(|c| (c.from, c.to)).collect();
        assert_eq!(times, [(3.0, 5.0), (9.0, 12.0), (12.0, 20.5), (20.5, 22.0)]);
    }

    #[test]
    fn remembers_each_film_and_survives_damage() {
        let id = std::process::id();
        let folder = std::env::temp_dir().join(format!("maggi-scripts-{id}"));
        let _ = fs::remove_dir_all(&folder);
        let store = Store::new(&folder, "film de");
        assert!(store.load().cues().is_empty());
        store.save(&Script::default()).unwrap();
        assert!(!folder.exists());

        let mut script = store.load();
        script.add(0.0, 9.0, vec![cue(1.0, 2.0)]);
        store.save(&script).unwrap();
        assert_eq!(store.load().cues(), script.cues());
        assert_eq!(store.load().progress, script.progress);
        assert!(Store::new(&folder, "film en").load().cues().is_empty());

        fs::write(&store.file, "{").unwrap();
        assert!(store.load().cues().is_empty());
        for index in 0..MOST + 5 {
            fs::write(folder.join(format!("{index}.json")), "{}").unwrap();
        }
        store.save(&script).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), MOST);
        fs::remove_dir_all(&folder).unwrap();
    }
}
