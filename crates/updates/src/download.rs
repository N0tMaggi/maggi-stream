//! Fetches a setup from the release page. Every address is built here, the only thing
//! taken from an answer is the way to GitHub's own storage.

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ureq::http::{Response, header};
use ureq::{Agent, Body};

use crate::github::{Patience, agent, unreachable};
use crate::setup::{Folder, Setup};
use crate::{Error, Result, Version};

pub const FOLDER_PREFIX: &str = "update-";

const RELEASES: &str = "https://github.com/N0tMaggi/maggi-stream/releases/download";
/// Where GitHub redirects downloads to.
const STORAGE: &str = "https://release-assets.githubusercontent.com";
const MAX_REDIRECTS: usize = 3;

const CHECKSUMS: &str = "SHA256SUMS.txt";
const MAX_CHECKSUMS: u64 = 64 * 1024;
/// Several times the size of a setup today.
const MAX_SETUP: u64 = 400 * 1024 * 1024;
const STALL: Duration = Duration::from_secs(20);

pub struct Source {
    releases: String,
    storage: String,
    user_agent: String,
    max_setup: u64,
    stall: Duration,
}

impl Source {
    pub fn github(user_agent: &str) -> Self {
        Self {
            releases: RELEASES.into(),
            storage: STORAGE.into(),
            user_agent: user_agent.into(),
            max_setup: MAX_SETUP,
            stall: STALL,
        }
    }

    /// Stores the setup in a new folder inside `parent` and compares it with the
    /// checksum of the release. Leaves nothing behind when it fails.
    pub fn download(
        &self,
        version: Version,
        name: &str,
        parent: &Path,
        cancelled: &AtomicBool,
        on_percent: impl FnMut(u8),
    ) -> Result<Setup> {
        let agent = agent(&self.user_agent, Patience::Stall(self.stall));
        let release = format!("{}/v{version}", self.releases);
        let checksums = self
            .get(&agent, format!("{release}/{CHECKSUMS}"))?
            .into_body()
            .into_with_config()
            .limit(MAX_CHECKSUMS)
            .read_to_string()
            .map_err(unreachable)?;
        let checksum = find_checksum(&checksums, name).ok_or(Error::Damaged)?;

        let setup = self.get(&agent, format!("{release}/{name}"))?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let id = now.unwrap_or_default().as_nanos();
        let folder = Folder::create(parent.join(format!("{FOLDER_PREFIX}{id}")))?;
        self.store(setup, &folder.path().join(name), cancelled, on_percent)?;
        let setup = Setup::verify(folder, name, checksum)?;
        // Cancelled while the file was being read again.
        check(cancelled)?;
        Ok(setup)
    }

    /// Follows redirects by hand, and only to the storage of GitHub.
    fn get(&self, agent: &Agent, mut address: String) -> Result<Response<Body>> {
        for _ in 0..=MAX_REDIRECTS {
            let response = agent
                .get(&address)
                // The length is only known without compression.
                .header(header::ACCEPT_ENCODING, "identity")
                .call()
                .map_err(unreachable)?;
            if response.status() == 200 {
                return Ok(response);
            }
            if !response.status().is_redirection() {
                return Err(Error::Refused(response.status().as_u16()));
            }
            address = response
                .headers()
                .get(header::LOCATION)
                .and_then(|target| target.to_str().ok())
                .filter(|target| is_below(target, &self.storage))
                .ok_or(Error::Unexpected)?
                .to_owned();
        }
        Err(Error::Unexpected)
    }

    fn store(
        &self,
        response: Response<Body>,
        path: &Path,
        cancelled: &AtomicBool,
        mut on_percent: impl FnMut(u8),
    ) -> Result<()> {
        let length: u64 = response
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|length| length.to_str().ok()?.parse().ok())
            .filter(|length| (1..=self.max_setup).contains(length))
            .ok_or(Error::Unexpected)?;
        // Also keeps another start of the app from tidying it up.
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(path)
            .map_err(Error::Disk)?;
        let mut body = response.into_body().into_reader();
        let mut buffer = vec![0; 64 * 1024];
        let (mut stored, mut shown) = (0, None);
        loop {
            check(cancelled)?;
            let read = body
                .read(&mut buffer)
                .map_err(|error| Error::Unreachable(error.to_string()))?;
            if read == 0 {
                break;
            }
            stored += read as u64;
            if stored > length {
                return Err(Error::Unexpected);
            }
            file.write_all(&buffer[..read]).map_err(Error::Disk)?;
            let percent = (stored * 100 / length) as u8;
            if shown.replace(percent) != Some(percent) {
                on_percent(percent);
            }
        }
        if stored < length {
            return Err(Error::Unexpected);
        }
        Ok(())
    }
}

fn check(cancelled: &AtomicBool) -> Result<()> {
    if cancelled.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    Ok(())
}

/// `origin` is a scheme and a host without a slash at the end.
fn is_below(address: &str, origin: &str) -> bool {
    address
        .strip_prefix(origin)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// The one line for exactly this file name, as written by `sha256sum`.
fn find_checksum<'a>(checksums: &'a str, name: &str) -> Option<&'a str> {
    let mut lines = checksums
        .lines()
        .filter_map(|line| line.split_once("  "))
        .filter(|(_, file)| *file == name);
    let (checksum, _) = lines.next()?;
    let is_hash = checksum.len() == 64
        && checksum
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    (is_hash && lines.next().is_none()).then_some(checksum)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub mod tests {
    use std::fs;
    use std::path::PathBuf;

    use sha2::{Digest, Sha256};

    use super::*;
    use crate::github::tests::{Server, ok};

    const NAME: &str = "maggi-stream-1.3.0-windows-x64-setup.exe";
    const SETUP: &str = "no real setup";

    struct Parent(PathBuf);

    impl Parent {
        fn new(name: &str) -> Self {
            let id = std::process::id();
            Self(std::env::temp_dir().join(format!("maggi-download-{name}-{id}")))
        }

        fn is_empty(&self) -> bool {
            fs::read_dir(&self.0).map_or(true, |mut entries| entries.next().is_none())
        }
    }

    impl Drop for Parent {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub fn checksums(name: &str, content: &str) -> String {
        let hash: String = Sha256::digest(content)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let other = "0".repeat(64);
        ok(&format!("{other}  other.zip\n{hash}  {name}\n"))
    }

    /// Release page and storage in one server.
    pub fn source(server: &Server) -> Source {
        Source {
            releases: format!("{}/download", server.origin),
            storage: server.origin.clone(),
            stall: Duration::from_millis(400),
            ..Source::github("maggi-stream/1.2.3")
        }
    }

    fn redirect(target: &str) -> String {
        format!(
            "HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
    }

    /// Answers for the list of checksums and for the setup.
    fn serve(checksums: String, setup: String) -> Server {
        Server::choose(move |path| {
            if path.ends_with(CHECKSUMS) {
                checksums.clone()
            } else {
                setup.clone()
            }
        })
    }

    fn fetch(source: &Source, parent: &Parent) -> Result<Setup> {
        let version = Version::parse("1.3.0").unwrap();
        source.download(version, NAME, &parent.0, &AtomicBool::new(false), |_| ())
    }

    fn fails(name: &str, server: &Server) -> Error {
        let parent = Parent::new(name);
        let error = fetch(&source(server), &parent).err().unwrap();
        assert!(parent.is_empty(), "{name} left something behind");
        error
    }

    #[test]
    fn uses_https_and_the_known_hosts() {
        let source = Source::github("maggi-stream/1.2.3");
        assert!(source.releases.starts_with("https://github.com/N0tMaggi/"));
        for (address, allowed) in [
            ("https://release-assets.githubusercontent.com/a?b=c", true),
            ("http://release-assets.githubusercontent.com/a", false),
            ("https://release-assets.githubusercontent.com", false),
            ("https://release-assets.githubusercontent.com:8443/a", false),
            (
                "https://release-assets.githubusercontent.com.evil.example/a",
                false,
            ),
            (
                "https://release-assets.githubusercontent.com@evil.example/a",
                false,
            ),
            (
                "https://evil.example/release-assets.githubusercontent.com/",
                false,
            ),
            ("//release-assets.githubusercontent.com/a", false),
            ("/a", false),
        ] {
            assert_eq!(is_below(address, &source.storage), allowed, "{address}");
        }
    }

    #[test]
    fn follows_the_storage_and_verifies_the_setup() {
        let parent = Parent::new("good");
        let server = Server::choose(|path| match path {
            "/download/v1.3.0/SHA256SUMS.txt" => redirect("/sums"),
            "/sums" => checksums(NAME, SETUP),
            "/download/v1.3.0/maggi-stream-1.3.0-windows-x64-setup.exe" => redirect("/setup"),
            "/setup" => ok(SETUP),
            other => panic!("{other}"),
        });
        let mut percents = Vec::new();
        let version = Version::parse("1.3.0").unwrap();
        let go_on = AtomicBool::new(false);
        let setup = source(&server)
            .download(version, NAME, &parent.0, &go_on, |p| percents.push(p))
            .unwrap();
        assert_eq!(percents.last(), Some(&100));
        assert_eq!(server.requests().len(), 4);
        assert!(!parent.is_empty());
        drop(setup);
        assert!(parent.is_empty());
    }

    #[test]
    fn a_wrong_checksum_is_refused() {
        let server = serve(checksums(NAME, "something else"), ok(SETUP));
        assert!(matches!(fails("wrong", &server), Error::Damaged));
    }

    #[test]
    fn a_missing_or_unclear_line_is_refused() {
        let hash = "a".repeat(64);
        for lines in [
            String::new(),
            format!("{hash}  other.exe"),
            format!("{hash}  x{NAME}"),
            format!("{hash}  {NAME}.txt"),
            format!("{hash} {NAME}"),
            format!("{}  {NAME}", "a".repeat(63)),
            format!("{}  {NAME}", "A".repeat(64)),
            format!("{hash}  {NAME}\n{hash}  {NAME}"),
        ] {
            assert_eq!(find_checksum(&lines, NAME), None, "{lines}");
        }
        let server = serve(checksums("other.exe", SETUP), ok(SETUP));
        assert!(matches!(fails("missing", &server), Error::Damaged));
        assert_eq!(server.requests().len(), 1);
    }

    #[test]
    fn a_setup_that_is_too_large_is_refused() {
        let server = serve(checksums(NAME, SETUP), ok(SETUP));
        let parent = Parent::new("large");
        let small = Source {
            max_setup: SETUP.len() as u64 - 1,
            ..source(&server)
        };
        assert!(matches!(fetch(&small, &parent), Err(Error::Unexpected)));
        assert!(parent.is_empty());
        // Without a length the size cannot be judged beforehand.
        let endless = format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{SETUP}");
        let server = serve(checksums(NAME, SETUP), endless);
        assert!(matches!(fails("endless", &server), Error::Unexpected));
    }

    #[test]
    fn other_hosts_are_not_even_asked() {
        let foreign = Server::start(ok(SETUP));
        let secure = foreign.origin.replace("http:", "https:");
        for target in [&foreign.origin, &secure] {
            let server = serve(checksums(NAME, SETUP), redirect(&format!("{target}/setup")));
            assert!(matches!(fails("foreign", &server), Error::Unexpected));
        }
        assert!(foreign.requests().is_empty());
    }

    #[test]
    fn redirects_in_circles_end() {
        let server = Server::choose(|_| redirect("/again"));
        assert!(matches!(fails("circle", &server), Error::Unexpected));
        assert_eq!(server.requests().len(), MAX_REDIRECTS + 1);
    }

    #[test]
    fn a_stalled_or_broken_download_ends() {
        let half = format!("HTTP/1.1 200 OK\r\nContent-Length: 999\r\n\r\n{SETUP}");
        let server = serve(checksums(NAME, SETUP), half.clone());
        assert!(matches!(
            fails("broken", &server),
            Error::Unreachable(_) | Error::Unexpected
        ));
        let server = serve(checksums(NAME, SETUP), format!("{half}{}", Server::HOLD));
        assert!(matches!(fails("stalled", &server), Error::Unreachable(_)));
        let server = serve(checksums(NAME, SETUP), Server::HOLD.into());
        assert!(matches!(fails("silent", &server), Error::Unreachable(_)));
    }

    #[test]
    fn cancelling_deletes_what_is_there() {
        let content = "x".repeat(1024 * 1024);
        let server = serve(checksums(NAME, &content), ok(&content));
        let parent = Parent::new("cancel");
        let cancelled = AtomicBool::new(false);
        let version = Version::parse("1.3.0").unwrap();
        let result = source(&server).download(version, NAME, &parent.0, &cancelled, |percent| {
            assert!(!parent.is_empty() && percent < 100);
            cancelled.store(true, Ordering::Relaxed);
        });
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(parent.is_empty());
    }
}
