//! The files the speech engine needs. They are downloaded once, when somebody wants
//! subtitles for the first time, and compared with the checksums in here.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};
use ureq::http::{Response, header};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Body};

use crate::error::{Error, Result};

const HUB: &str = "https://huggingface.co";
/// Where the hub keeps large files: `cas-bridge.xethub.hf.co`, `us.aws.cdn.hf.co` and others.
const STORAGE: &str = ".hf.co";
const MAX_REDIRECTS: usize = 3;
const STALL: Duration = Duration::from_secs(30);
const PARTIAL: &str = "part";

struct Part {
    repository: &'static str,
    /// Fixed, so that nobody can exchange the file.
    revision: &'static str,
    name: &'static str,
    size: u64,
    sha256: &'static str,
}

/// Understands and translates. NVIDIA Canary 1B v2, CC BY 4.0.
const WORDS: Part = Part {
    repository: "handy-computer/canary-1b-v2-gguf",
    revision: "692af661b140183b60e44f55ad03c59e1e77d078",
    name: "canary-1b-v2-Q8_0.gguf",
    size: 1_144_290_016,
    sha256: "224f83d1bc487b3303b495a7d6874912fdece93de19d1a04b550829c30a5d289",
};
/// Finds speech. Silero VAD, MIT.
const SPEECH: Part = Part {
    repository: "handy-computer/silero-vad-v6.2-gguf",
    revision: "a9b2d61c20ae4ddf3644edb34969e8185a485448",
    name: "silero-vad-v6.2-F32.gguf",
    size: 1_241_056,
    sha256: "0d871a800c420fdd5d1b17a3aea4296d1c39608f0ff4a9295eb76457eb1c88e6",
};
/// Tells languages apart. VoxLingua107 ECAPA-TDNN, Apache 2.0.
const LANGUAGE: Part = Part {
    repository: "handy-computer/lang-id-voxlingua107-ecapa-gguf",
    revision: "e59f0f3847e77723b7d58447ef9456fa0c7e9436",
    name: "lang-id-voxlingua107-ecapa-Q8_0.gguf",
    size: 26_693_632,
    sha256: "063e6cb0af3d53085fc7d68356dfde5ecee2ffa7bc79855f7e4ff930081bfe3a",
};
const PARTS: [Part; 3] = [SPEECH, LANGUAGE, WORDS];

/// The folder with the files.
#[derive(Debug, Clone)]
pub struct Model(PathBuf);

impl Model {
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }

    /// Bytes of all files together.
    pub fn size() -> u64 {
        PARTS.iter().map(|part| part.size).sum()
    }

    /// Changes whenever the subtitles would come out differently.
    pub(crate) fn id() -> &'static str {
        WORDS.sha256
    }

    pub fn is_installed(&self) -> bool {
        PARTS.iter().all(|part| self.has(part))
    }

    pub fn remove(&self) -> Result<()> {
        match fs::remove_dir_all(&self.0) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::Disk(error)),
            _ => Ok(()),
        }
    }

    /// Fetches what is missing. What has arrived stays after a lost connection or
    /// `cancelled`, and the next download goes on from there.
    pub fn download(&self, cancelled: &AtomicBool, on_percent: impl FnMut(u8)) -> Result<()> {
        self.fetch(&PARTS, &Source::hub(), cancelled, on_percent)
    }

    pub(crate) fn words(&self) -> PathBuf {
        self.0.join(WORDS.name)
    }

    pub(crate) fn speech(&self) -> PathBuf {
        self.0.join(SPEECH.name)
    }

    pub(crate) fn language(&self) -> PathBuf {
        self.0.join(LANGUAGE.name)
    }

    /// Files get their name only after the checksum was right, so the size is enough here.
    fn has(&self, part: &Part) -> bool {
        fs::metadata(self.0.join(part.name)).is_ok_and(|file| file.len() == part.size)
    }

    fn fetch(
        &self,
        parts: &[Part],
        source: &Source,
        cancelled: &AtomicBool,
        mut on_percent: impl FnMut(u8),
    ) -> Result<()> {
        fs::create_dir_all(&self.0).map_err(Error::Disk)?;
        let total: u64 = parts.iter().map(|part| part.size).sum();
        let mut before = 0;
        let mut shown = None;
        for part in parts {
            if !self.has(part) {
                source.fetch(part, &self.0, cancelled, |bytes| {
                    let percent = ((before + bytes) * 100 / total) as u8;
                    if shown.replace(percent) != Some(percent) {
                        on_percent(percent);
                    }
                })?;
            }
            before += part.size;
        }
        Ok(())
    }
}

struct Source {
    hub: String,
    /// Whether a redirect may lead to this address.
    trusts: fn(&str) -> bool,
    stall: Duration,
}

impl Source {
    fn hub() -> Self {
        Self {
            hub: HUB.into(),
            trusts: is_storage,
            stall: STALL,
        }
    }

    fn fetch(
        &self,
        part: &Part,
        folder: &Path,
        cancelled: &AtomicBool,
        mut on_bytes: impl FnMut(u64),
    ) -> Result<()> {
        let path = folder.join(part.name);
        let partial = path.with_added_extension(PARTIAL);
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&partial)
            .map_err(Error::Disk)?;
        let mut stored = file.seek(SeekFrom::End(0)).map_err(Error::Disk)?;
        if stored < part.size {
            let response = self.get(part, stored)?;
            if response.status() == 200 && stored > 0 {
                // The server starts over, so the file has to as well.
                file.set_len(0).map_err(Error::Disk)?;
                file.rewind().map_err(Error::Disk)?;
                stored = 0;
            }
            let mut body = response.into_body().into_reader();
            let mut buffer = vec![0; 256 * 1024];
            while stored < part.size {
                if cancelled.load(Ordering::Relaxed) {
                    return Err(Error::Cancelled);
                }
                let read = body
                    .read(&mut buffer)
                    .map_err(|error| Error::Unreachable(error.to_string()))?;
                if read == 0 {
                    return Err(Error::Unreachable("the connection was closed".into()));
                }
                file.write_all(&buffer[..read]).map_err(Error::Disk)?;
                stored += read as u64;
                on_bytes(stored.min(part.size));
            }
        }
        drop(file);
        if stored != part.size || !matches(&partial, part.sha256, cancelled)? {
            fs::remove_file(&partial).map_err(Error::Disk)?;
            return Err(Error::Damaged);
        }
        fs::rename(&partial, &path).map_err(Error::Disk)
    }

    /// Follows redirects by hand, and only to the storage of the hub.
    fn get(&self, part: &Part, from: u64) -> Result<Response<Body>> {
        let agent = self.agent();
        let mut address = format!(
            "{}/{}/resolve/{}/{}",
            self.hub, part.repository, part.revision, part.name
        );
        for _ in 0..=MAX_REDIRECTS {
            let response = agent
                .get(&address)
                .header(header::ACCEPT_ENCODING, "identity")
                .header(header::RANGE, format!("bytes={from}-"))
                .call()
                .map_err(|error| Error::Unreachable(error.to_string()))?;
            match response.status().as_u16() {
                200 | 206 => return Ok(response),
                300..=399 => {}
                status => return Err(Error::Refused(status)),
            }
            let target = response
                .headers()
                .get(header::LOCATION)
                .and_then(|target| target.to_str().ok())
                .ok_or(Error::Unexpected)?;
            address = if target.starts_with('/') && !target.starts_with("//") {
                format!("{}{target}", self.hub)
            } else if (self.trusts)(target) {
                target.to_owned()
            } else {
                return Err(Error::Unexpected);
            };
        }
        Err(Error::Unexpected)
    }

    fn agent(&self) -> Agent {
        Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_connect(Some(self.stall))
            .timeout_recv_response(Some(self.stall))
            .timeout_per_read(Some(self.stall))
            .user_agent(concat!("maggi-stream/", env!("CARGO_PKG_VERSION")))
            .tls_config(
                TlsConfig::builder()
                    .provider(TlsProvider::NativeTls)
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build()
            .into()
    }
}

fn is_storage(address: &str) -> bool {
    address
        .strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .and_then(|host| host.strip_suffix(STORAGE))
        .is_some_and(|name| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        })
}

fn matches(path: &Path, sha256: &str, cancelled: &AtomicBool) -> Result<bool> {
    let mut file = File::open(path).map_err(Error::Disk)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let read = file.read(&mut buffer).map_err(Error::Disk)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    let found: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok(found == sha256)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::io::BufRead;
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;

    use super::*;

    const CONTENT: &str = "no real model";
    /// Never the checksum of anything.
    const WRONG: &str = "00";

    /// Path and first byte of every request.
    type Requests = Arc<Mutex<Vec<(String, usize)>>>;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let id = std::process::id();
            let path = std::env::temp_dir().join(format!("maggi-model-{name}-{id}"));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }

        fn model(&self) -> Model {
            Model::new(self.0.clone())
        }

        fn files(&self) -> Vec<String> {
            fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn checksum() -> &'static str {
        let hash = Sha256::digest(CONTENT);
        let text: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        Box::leak(text.into_boxed_str())
    }

    fn part(sha256: &'static str) -> Part {
        Part {
            repository: "someone/model",
            revision: "abc",
            name: "model.gguf",
            size: CONTENT.len() as u64,
            sha256,
        }
    }

    /// Answers with what `answer` makes of path and range. Keeps both.
    fn serve(answer: impl Fn(&str, usize) -> String + Send + 'static) -> (Source, Requests) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let hub = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let requests = Arc::clone(&seen);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let head: Vec<String> = io::BufReader::new(&stream)
                    .lines()
                    .map_while(io::Result::ok)
                    .take_while(|line| !line.is_empty())
                    .collect();
                let path = head[0].split(' ').nth(1).unwrap().to_owned();
                let from = head
                    .iter()
                    .find_map(|line| {
                        line.to_lowercase()
                            .strip_prefix("range: bytes=")?
                            .strip_suffix('-')?
                            .parse()
                            .ok()
                    })
                    .unwrap();
                let _ = stream.write_all(answer(&path, from).as_bytes());
                requests.lock().unwrap().push((path, from));
            }
        });
        let source = Source {
            hub,
            trusts: |_| false,
            stall: Duration::from_millis(500),
        };
        (source, seen)
    }

    fn reply(status: &str, body: &str) -> String {
        let length = body.len();
        format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}")
    }

    fn fetch(folder: &Folder, source: &Source, part: Part) -> Result<Vec<u8>> {
        let mut percents = Vec::new();
        let go_on = AtomicBool::new(false);
        folder
            .model()
            .fetch(&[part], source, &go_on, |percent| percents.push(percent))?;
        Ok(percents)
    }

    #[test]
    fn only_the_storage_of_the_hub_is_trusted() {
        for (address, trusted) in [
            ("https://us.aws.cdn.hf.co/xet/a?b=c", true),
            ("https://cas-bridge.xethub.hf.co/a", true),
            ("http://us.aws.cdn.hf.co/a", false),
            ("https://.hf.co/a", false),
            ("https://evil.example/.hf.co", false),
            ("https://evil.example?x=.hf.co", false),
            ("https://evil.example#.hf.co", false),
            ("https://us.hf.co@evil.example/", false),
            ("https://evil.example\\.hf.co/", false),
            ("https://us.hf.co.evil.example/", false),
            ("https://us.hf.co:8443/", false),
        ] {
            assert_eq!(is_storage(address), trusted, "{address}");
        }
    }

    #[test]
    fn downloads_verifies_and_does_not_ask_again() {
        let folder = Folder::new("good");
        let (source, seen) = serve(|path, _| {
            match path {
            "/someone/model/resolve/abc/model.gguf" => {
                "HTTP/1.1 302 Found\r\nLocation: /elsewhere\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into()
            }
            _ => reply("200 OK", CONTENT),
        }
        });
        let percents = fetch(&folder, &source, part(checksum())).unwrap();
        assert_eq!(percents.last(), Some(&100));
        assert_eq!(folder.files(), ["model.gguf"]);
        fetch(&folder, &source, part(checksum())).unwrap();
        assert_eq!(seen.lock().unwrap().len(), 2);
    }

    #[test]
    fn goes_on_after_a_lost_connection() {
        let folder = Folder::new("resume");
        let (source, seen) = serve(|_, from| {
            if from == 0 {
                let length = CONTENT.len();
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{}",
                    &CONTENT[..5]
                )
            } else {
                reply("206 Partial Content", &CONTENT[from..])
            }
        });
        assert!(matches!(
            fetch(&folder, &source, part(checksum())),
            Err(Error::Unreachable(_))
        ));
        assert_eq!(folder.files(), ["model.gguf.part"]);
        assert!(!folder.model().has(&part(checksum())));
        fetch(&folder, &source, part(checksum())).unwrap();
        assert_eq!(
            fs::read_to_string(folder.0.join("model.gguf")).unwrap(),
            CONTENT
        );
        let ranges: Vec<_> = seen.lock().unwrap().iter().map(|(_, from)| *from).collect();
        assert_eq!(ranges, [0, 5]);
    }

    #[test]
    fn starts_over_when_the_server_does() {
        let folder = Folder::new("over");
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(folder.0.join("model.gguf.part"), "old").unwrap();
        let (source, _) = serve(|_, _| reply("200 OK", CONTENT));
        fetch(&folder, &source, part(checksum())).unwrap();
        assert_eq!(folder.files(), ["model.gguf"]);
    }

    #[test]
    fn a_wrong_file_is_deleted() {
        let folder = Folder::new("wrong");
        let (source, _) = serve(|_, _| reply("200 OK", CONTENT));
        assert!(matches!(
            fetch(&folder, &source, part(WRONG)),
            Err(Error::Damaged)
        ));
        assert!(folder.files().is_empty());
    }

    #[test]
    fn foreign_redirects_and_refusals_end_the_download() {
        let folder = Folder::new("refused");
        let (source, _) = serve(|_, _| {
            "HTTP/1.1 302 Found\r\nLocation: https://evil.example/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into()
        });
        assert!(matches!(
            fetch(&folder, &source, part(checksum())),
            Err(Error::Unexpected)
        ));
        let (source, _) = serve(|_, _| reply("404 Not Found", ""));
        assert!(matches!(
            fetch(&folder, &source, part(checksum())),
            Err(Error::Refused(404))
        ));
    }

    #[test]
    fn cancelling_keeps_what_has_arrived() {
        let folder = Folder::new("cancel");
        let (source, _) = serve(|_, _| reply("200 OK", CONTENT));
        let stop = AtomicBool::new(true);
        let result = folder
            .model()
            .fetch(&[part(checksum())], &source, &stop, |_| ());
        assert!(matches!(result, Err(Error::Cancelled)));
        assert_eq!(folder.files(), ["model.gguf.part"]);
        folder.model().remove().unwrap();
        folder.model().remove().unwrap();
    }
}
