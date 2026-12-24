//! Windows gets a new version by running the setup of that version.

mod browser;
pub mod download;
mod installed;
mod setup;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub use self::browser::open;
use self::download::Source;
use self::setup::Setup;
use crate::{Edition, Error, Result, Version, lock};

pub struct Installer {
    /// Downloads get folders in here.
    pub folder: PathBuf,
    pub edition: Edition,
    pub source: Source,
    pub installable: bool,
    cancelled: Mutex<Arc<AtomicBool>>,
    ready: Mutex<Option<Setup>>,
}

impl Installer {
    pub fn new(folder: PathBuf, edition: Edition, user_agent: &str) -> Self {
        Self {
            folder,
            edition,
            source: Source::github(user_agent),
            installable: edition.is_installed_copy(),
            cancelled: Mutex::default(),
            ready: Mutex::default(),
        }
    }

    pub fn can_install(&self) -> bool {
        self.installable
    }

    pub fn download(&self, version: Version, on_percent: impl FnMut(u8)) -> Result<()> {
        let cancelled = Arc::new(AtomicBool::new(false));
        lock(&self.cancelled).clone_from(&cancelled);
        let name = self.edition.setup_name(version);
        let setup = self
            .source
            .download(version, &name, &self.folder, &cancelled, on_percent)?;
        let mut ready = lock(&self.ready);
        if cancelled.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        *ready = Some(setup);
        Ok(())
    }

    pub fn cancel(&self) {
        lock(&self.cancelled).store(true, Ordering::Relaxed);
        *lock(&self.ready) = None;
    }

    pub fn install(&self) -> Result<()> {
        let setup = lock(&self.ready).take().ok_or(Error::NothingNew)?;
        setup.start(self.edition.setup_arguments())
    }

    /// Downloads of a run that has ended early, and the setup this version came from.
    /// Files in use, such as a download of another window, cannot be deleted.
    pub fn remove_leftovers(&self) {
        for entry in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with(download::FOLDER_PREFIX) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}
