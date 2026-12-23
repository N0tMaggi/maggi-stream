//! Tells whether GitHub has a newer release, and installs it when asked to.
//!
//! [`Updates::refresh`], [`Updates::check`] and [`Updates::download`] block, so run
//! them on a worker thread. Nothing is downloaded before [`Updates::download`].

mod browser;
mod download;
mod edition;
mod github;
mod setup;
mod version;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use download::Source;
pub use edition::Edition;
use setup::Setup;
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
    #[error("This copy was not installed by the setup.")]
    Portable,
    #[error("The download was cancelled.")]
    Cancelled,
    #[error("The download does not match the checksum of the release.")]
    Damaged,
    #[error("The download could not be stored: {0}")]
    Disk(std::io::Error),
    #[error("The setup could not be started: {0}")]
    NoSetup(std::io::Error),
}

/// What went wrong with an update, as far as the user has to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Problem {
    Download,
    Damaged,
    Disk,
    Setup,
}

impl Error {
    /// `None` after [`Updates::cancel`].
    pub fn problem(&self) -> Option<Problem> {
        match self {
            Self::Cancelled => None,
            Self::Damaged => Some(Problem::Damaged),
            Self::Disk(_) => Some(Problem::Disk),
            Self::NoSetup(_) | Self::Portable => Some(Problem::Setup),
            _ => Some(Problem::Download),
        }
    }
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
    edition: Edition,
    source: Source,
    installable: bool,
    record: Mutex<Record>,
    cancelled: Mutex<Arc<AtomicBool>>,
    ready: Mutex<Option<Setup>>,
}

impl Updates {
    /// `file` keeps the time of the last check, downloads get a folder beside it.
    /// A missing or broken file counts as never checked.
    pub fn load(file: PathBuf, edition: Edition) -> Self {
        let record = fs::read(&file)
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        let installed = env!("CARGO_PKG_VERSION");
        let user_agent = format!("{}/{installed}", edition.product());
        let updates = Self {
            file,
            address: github::LATEST_RELEASE.into(),
            source: Source::github(&user_agent),
            user_agent,
            installed: Version::parse(installed).unwrap_or_default(),
            edition,
            installable: edition.is_installed_copy(),
            record: Mutex::new(record),
            cancelled: Mutex::default(),
            ready: Mutex::default(),
        };
        updates.remove_leftovers();
        updates
    }

    /// The version of this app. All apps of the workspace share it.
    pub fn installed(&self) -> Version {
        self.installed
    }

    /// For the check after the start: asks GitHub at most once a day and keeps
    /// failures to itself. Returns the version to announce, if there is one.
    pub fn refresh(&self) -> Option<Version> {
        // Right after an update its setup was still running.
        self.remove_leftovers();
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

    /// Whether [`Self::download`] and [`Self::install`] can replace this copy. A portable
    /// one has to be replaced by hand.
    pub fn can_install(&self) -> bool {
        self.installable
    }

    /// Downloads and verifies the setup of the version found last and keeps it for
    /// [`Self::install`]. Reports every new percent.
    pub fn download(&self, on_percent: impl FnMut(u8)) -> Result<()> {
        if !self.installable {
            return Err(Error::Portable);
        }
        let version = self.available().ok_or(Error::NothingNew)?;
        let cancelled = Arc::new(AtomicBool::new(false));
        lock(&self.cancelled).clone_from(&cancelled);
        let folder = self.file.with_file_name("");
        let name = self.edition.setup_name(version);
        let setup = self
            .source
            .download(version, &name, &folder, &cancelled, on_percent)?;
        let mut ready = lock(&self.ready);
        if cancelled.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        *ready = Some(setup);
        Ok(())
    }

    /// Stops [`Self::download`] and deletes what it has stored.
    pub fn cancel(&self) {
        lock(&self.cancelled).store(true, Ordering::Relaxed);
        *lock(&self.ready) = None;
    }

    /// Starts the downloaded setup. It waits for the app to end, so end it right away.
    /// The setup starts the new version.
    pub fn install(&self) -> Result<()> {
        let setup = lock(&self.ready).take().ok_or(Error::NothingNew)?;
        setup.start(self.edition.setup_arguments())
    }

    /// Downloads of a run that has ended early, and the setup this version came from.
    /// Files in use, such as a download of another window, cannot be deleted.
    fn remove_leftovers(&self) {
        let Some(entries) = self.file.parent().and_then(|p| fs::read_dir(p).ok()) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with(download::FOLDER_PREFIX) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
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
        lock(&self.record)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
    use crate::github::tests::{Server, ok, release};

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
                installable: true,
                source: download::tests::source(server),
                ..Updates::load(self.0.join("updates.json"), Edition::Standard)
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
        let updates = Updates::load(PathBuf::new(), Edition::Standard);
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

    /// Announces `tag` and offers a setup that is only text, so it can never run.
    fn offer(tag: &'static str) -> Server {
        let name = format!("maggi-stream-{}-windows-x64-setup.exe", &tag[1..]);
        Server::choose(move |path| {
            if path == "/latest" {
                release(tag)
            } else if path.ends_with("SHA256SUMS.txt") {
                download::tests::checksums(&name, "text")
            } else {
                ok("text")
            }
        })
    }

    #[test]
    fn downloads_only_on_request_and_starts_only_what_is_ready() {
        let folder = Folder::new("install");
        let server = offer("v1.3.0");
        let updates = folder.start(&server);
        updates.refresh_at(NOW);
        assert_eq!(server.requests().len(), 1);
        assert!(matches!(updates.install(), Err(Error::NothingNew)));

        updates.download(|_| ()).unwrap();
        updates.cancel();
        assert!(matches!(updates.install(), Err(Error::NothingNew)));

        updates.download(|_| ()).unwrap();
        let error = updates.install().unwrap_err();
        assert_eq!(error.problem(), Some(Problem::Setup));
        let left: Vec<_> = fs::read_dir(&folder.0).unwrap().flatten().collect();
        assert_eq!(left.len(), 1, "{left:?}");
    }

    #[test]
    fn neither_downgrades_nor_replaces_a_portable_copy() {
        for tag in ["v1.2.3", "v1.2.2"] {
            let folder = Folder::new(&format!("down-{tag}"));
            let server = offer(tag);
            let updates = folder.start(&server);
            updates.check_at(NOW).unwrap();
            assert!(matches!(updates.download(|_| ()), Err(Error::NothingNew)));
            assert_eq!(server.requests().len(), 1);
        }
        let folder = Folder::new("portable");
        let server = offer("v1.3.0");
        let portable = Updates {
            installable: false,
            ..folder.start(&server)
        };
        portable.check_at(NOW).unwrap();
        assert!(matches!(portable.download(|_| ()), Err(Error::Portable)));
        assert_eq!(server.requests().len(), 1);
    }

    #[test]
    fn tidies_up_unfinished_downloads_and_nothing_else() {
        let folder = Folder::new("leftovers");
        for name in ["update-1", "other"] {
            fs::create_dir_all(folder.0.join(name)).unwrap();
            fs::write(folder.0.join(name).join("file"), "x").unwrap();
        }
        fs::write(folder.0.join("updates.json"), "{}").unwrap();
        Updates::load(folder.0.join("updates.json"), Edition::Lite);
        assert!(!folder.0.join("update-1").exists());
        assert!(folder.0.join("other").exists());
        assert!(folder.0.join("updates.json").exists());
    }
}
