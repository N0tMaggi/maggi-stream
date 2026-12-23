//! Tells whether GitHub has a newer release. Downloads and installs nothing.
//!
//! [`Updates::refresh`] and [`Updates::check`] block, so run them on a worker thread.

mod browser;
mod github;
mod version;

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub use version::Version;

const DAY: u64 = 24 * 60 * 60;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("GitHub cannot be reached: {0}")]
    Unreachable(String),
    /// Also the answer for a repository that is private or has no release yet.
    #[error("GitHub answered with status {0}.")]
    Refused(u16),
    #[error("GitHub sent an unexpected answer.")]
    Unexpected,
    #[error("There is no newer version to show.")]
    NothingNew,
    #[error("The browser could not be opened.")]
    NoBrowser,
}

/// What is remembered between two starts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    /// Seconds since 1970 of the last attempt, successful or not.
    last_check: u64,
    latest: Option<Version>,
    dismissed: Option<Version>,
}

pub struct Updates {
    file: PathBuf,
    address: String,
    user_agent: String,
    installed: Version,
    record: Mutex<Record>,
}

impl Updates {
    /// `file` keeps the time of the last check, `product` is the name GitHub sees.
    /// A missing or broken file counts as never checked.
    pub fn load(file: PathBuf, product: &str) -> Self {
        let record = fs::read(&file)
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        let installed = env!("CARGO_PKG_VERSION");
        Self {
            file,
            address: github::LATEST_RELEASE.into(),
            user_agent: format!("{product}/{installed}"),
            installed: Version::parse(installed).unwrap_or_default(),
            record: Mutex::new(record),
        }
    }

    /// The version of this app. All apps of the workspace share it.
    pub fn installed(&self) -> Version {
        self.installed
    }

    /// For the check after the start: asks GitHub at most once a day and keeps
    /// failures to itself. Returns the version to announce, if there is one.
    pub fn refresh(&self) -> Option<Version> {
        self.refresh_at(now())
    }

    /// For a check by hand: asks GitHub in any case, also returns a dismissed version.
    pub fn check(&self) -> Result<Option<Version>> {
        self.check_at(now())
    }

    /// Does not announce the version found last again. A later one is announced.
    pub fn dismiss(&self) {
        self.change(|record| record.dismissed = record.latest);
    }

    /// Shows the release found last in the default browser. Call it on the window
    /// thread, Windows wants COM to be ready there.
    pub fn open_page(&self) -> Result<()> {
        let version = self.available().ok_or(Error::NothingNew)?;
        browser::open(&github::release_page(version))
    }

    fn refresh_at(&self, now: u64) -> Option<Version> {
        let last = self.lock().last_check;
        // A time in the future comes from a clock that was wrong.
        if last > now || now - last >= DAY {
            let _ = self.check_at(now);
        }
        let dismissed = self.lock().dismissed;
        self.available()
            .filter(|version| Some(*version) != dismissed)
    }

    fn check_at(&self, now: u64) -> Result<Option<Version>> {
        self.change(|record| record.last_check = now);
        let latest = github::latest(&self.address, &self.user_agent)?;
        self.change(|record| record.latest = latest);
        Ok(self.available())
    }

    fn available(&self) -> Option<Version> {
        self.lock().latest.filter(|latest| *latest > self.installed)
    }

    /// Without a writable file everything is remembered until the app ends.
    fn change(&self, change: impl FnOnce(&mut Record)) {
        let mut record = self.lock();
        change(&mut record);
        if let Ok(text) = serde_json::to_vec(&*record) {
            let _ = self.file.parent().map(fs::create_dir_all);
            let _ = fs::write(&self.file, text);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Record> {
        self.record.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::github::tests::{Server, release};

    const NOW: u64 = 1_800_000_000;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let id = std::process::id();
            Self(std::env::temp_dir().join(format!("maggi-updates-{name}-{id}")))
        }

        /// The app after a start, with version 1.2.3 and `server` as GitHub.
        fn start(&self, server: &Server) -> Updates {
            Updates {
                address: server.address.clone(),
                installed: Version::parse("1.2.3").unwrap(),
                ..Updates::load(self.0.join("updates.json"), "maggi-stream")
            }
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn version(text: &str) -> Option<Version> {
        Some(Version::parse(text).unwrap())
    }

    #[test]
    fn knows_its_own_version() {
        let updates = Updates::load(PathBuf::new(), "maggi-stream");
        assert_eq!(updates.installed().to_string(), env!("CARGO_PKG_VERSION"));
        assert!(updates.address.starts_with("https://api.github.com/"));
    }

    #[test]
    fn asks_once_a_day_and_remembers_the_answer() {
        let folder = Folder::new("daily");
        let server = Server::start(release("v1.3.0"));
        assert_eq!(folder.start(&server).refresh_at(NOW), version("1.3.0"));
        // Another start on the same day.
        assert_eq!(
            folder.start(&server).refresh_at(NOW + DAY - 1),
            version("1.3.0")
        );
        assert_eq!(server.requests().len(), 1);
        folder.start(&server).refresh_at(NOW + DAY);
        assert_eq!(server.requests().len(), 2);
        // The clock was put back.
        folder.start(&server).refresh_at(NOW - DAY);
        assert_eq!(server.requests().len(), 3);
    }

    #[test]
    fn a_failed_attempt_counts_and_keeps_what_is_known() {
        let folder = Folder::new("failed");
        folder
            .start(&Server::start(release("v1.3.0")))
            .refresh_at(NOW);
        let offline = Server::start("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".into());
        let updates = folder.start(&offline);
        assert_eq!(updates.refresh_at(NOW + DAY), version("1.3.0"));
        updates.refresh_at(NOW + DAY + 1);
        assert_eq!(offline.requests().len(), 1);
        assert!(matches!(
            updates.check_at(NOW + DAY + 2),
            Err(Error::Refused(404))
        ));
    }

    #[test]
    fn a_dismissed_version_stays_hidden_until_the_next_one() {
        let folder = Folder::new("dismissed");
        let updates = folder.start(&Server::start(release("v1.3.0")));
        updates.refresh_at(NOW);
        updates.dismiss();
        assert_eq!(updates.refresh_at(NOW + 1), None);
        assert_eq!(updates.check_at(NOW + 2).unwrap(), version("1.3.0"));

        let next = folder.start(&Server::start(release("v1.3.1")));
        assert_eq!(next.refresh_at(NOW + 3), None);
        assert_eq!(next.refresh_at(NOW + 2 * DAY), version("1.3.1"));
    }

    #[test]
    fn the_same_or_an_older_version_is_no_news() {
        for tag in ["v1.2.3", "v1.2.2", "v0.9.9"] {
            let folder = Folder::new(tag);
            let updates = folder.start(&Server::start(release(tag)));
            assert_eq!(updates.check_at(NOW).unwrap(), None);
            assert_eq!(updates.refresh_at(NOW), None);
            assert!(matches!(updates.open_page(), Err(Error::NothingNew)));
        }
    }

    #[test]
    fn a_broken_file_counts_as_never_checked() {
        let folder = Folder::new("broken");
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(folder.0.join("updates.json"), "{oops").unwrap();
        let server = Server::start(release("v2.0.0"));
        assert_eq!(folder.start(&server).refresh_at(NOW), version("2.0.0"));
    }
}
