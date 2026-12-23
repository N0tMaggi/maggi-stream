use std::time::Duration;

use serde::Deserialize;
use ureq::Agent;
use ureq::http::header;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::{Error, Result, Version};

pub const LATEST_RELEASE: &str =
    "https://api.github.com/repos/N0tMaggi/maggi-stream/releases/latest";
const RELEASE_PAGES: &str = "https://github.com/N0tMaggi/maggi-stream/releases/tag";

const TIMEOUT: Duration = Duration::from_secs(8);
/// The notes of a release are part of the answer.
const MAX_BODY: u64 = 1024 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

/// Built from the checked version only, never from an address in the answer.
pub fn release_page(version: Version) -> String {
    format!("{RELEASE_PAGES}/v{version}")
}

/// The newest finished release, `None` if the newest one is a draft or a pre-release.
pub fn latest(address: &str, user_agent: &str) -> Result<Option<Version>> {
    let body = get(address, user_agent, TIMEOUT)?;
    let release: Release = serde_json::from_slice(&body).map_err(|_| Error::Unexpected)?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    release
        .tag_name
        .strip_prefix('v')
        .and_then(Version::parse)
        .map(Some)
        .ok_or(Error::Unexpected)
}

fn get(address: &str, user_agent: &str, timeout: Duration) -> Result<Vec<u8>> {
    let agent: Agent = Agent::config_builder()
        .http_status_as_error(false)
        // The address is fixed, a redirect ends up as an unexpected status.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .timeout_global(Some(timeout))
        .user_agent(user_agent)
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let unreachable = |error: ureq::Error| Error::Unreachable(error.to_string());
    let response = agent
        .get(address)
        .header(header::ACCEPT, "application/vnd.github+json")
        .call()
        .map_err(unreachable)?;
    if response.status() != 200 {
        return Err(Error::Refused(response.status().as_u16()));
    }
    response
        .into_body()
        .into_with_config()
        .limit(MAX_BODY)
        .read_to_vec()
        .map_err(unreachable)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;

    use super::*;

    /// Gives the same answer to every request. An empty one keeps the client waiting.
    pub struct Server {
        pub address: String,
        requests: Arc<Mutex<Vec<String>>>,
    }

    impl Server {
        pub fn start(answer: String) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}/latest", listener.local_addr().unwrap());
            let requests = Arc::new(Mutex::new(Vec::new()));
            let seen = requests.clone();
            thread::spawn(move || {
                let mut open = Vec::new();
                for stream in listener.incoming() {
                    let mut stream = stream.unwrap();
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        let mut byte = [0];
                        stream.read_exact(&mut byte).unwrap();
                        request.push(byte[0]);
                    }
                    seen.lock()
                        .unwrap()
                        .push(String::from_utf8(request).unwrap());
                    // The client may hang up early.
                    let _ = stream.write_all(answer.as_bytes());
                    if answer.is_empty() {
                        open.push(stream);
                    }
                }
            });
            Self { address, requests }
        }

        pub fn requests(&self) -> Vec<String> {
            self.requests.lock().unwrap().clone()
        }
    }

    fn ok(body: &str) -> String {
        let length = body.len();
        format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}")
    }

    pub fn release(tag: &str) -> String {
        ok(&format!(
            r#"{{"tag_name":"{tag}","draft":false,"prerelease":false,"html_url":"https://evil.example"}}"#
        ))
    }

    fn ask(answer: String) -> Result<Option<Version>> {
        latest(&Server::start(answer).address, "maggi-stream/1.2.3")
    }

    #[test]
    fn sends_only_name_and_version_of_the_app() {
        let server = Server::start(release("v1.3.0"));
        let found = latest(&server.address, "maggi-stream/1.2.3")
            .unwrap()
            .unwrap();
        assert_eq!(
            release_page(found),
            "https://github.com/N0tMaggi/maggi-stream/releases/tag/v1.3.0"
        );
        let request = server.requests().remove(0).to_lowercase();
        let mut headers: Vec<_> = request
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(':'))
            .filter(|(name, _)| *name != "host")
            .map(|(name, value)| (name, value.trim()))
            .collect();
        headers.sort_unstable();
        assert_eq!(
            headers,
            [
                ("accept", "application/vnd.github+json"),
                ("accept-encoding", "gzip"),
                ("user-agent", "maggi-stream/1.2.3"),
            ]
        );
    }

    #[test]
    fn drafts_and_pre_releases_do_not_count() {
        for flags in [
            r#""draft":true,"prerelease":false"#,
            r#""draft":false,"prerelease":true"#,
        ] {
            let answer = ok(&format!(r#"{{"tag_name":"v9.0.0",{flags}}}"#));
            assert_eq!(ask(answer).unwrap(), None);
        }
    }

    #[test]
    fn malformed_answers_are_errors() {
        for body in ["", "<html>", "[]", "{}", r#"{"tag_name":"v2.0.0"}"#] {
            assert!(matches!(ask(ok(body)), Err(Error::Unexpected)), "{body}");
        }
        for tag in ["2.0.0", "v2.0", "v2.0.0-beta", "nightly", "v2.0.0/../../x"] {
            assert!(matches!(ask(release(tag)), Err(Error::Unexpected)), "{tag}");
        }
    }

    #[test]
    fn refusals_and_redirects_are_errors() {
        for status in [301, 302, 403, 404, 429, 500] {
            let target = Server::start(release("v9.0.0"));
            let answer = format!(
                "HTTP/1.1 {status} X\r\nLocation: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                target.address
            );
            assert!(matches!(ask(answer), Err(Error::Refused(code)) if code == status));
            assert!(target.requests().is_empty());
        }
    }

    #[test]
    fn a_huge_answer_is_cut_off() {
        let notes = "x".repeat(MAX_BODY as usize);
        let answer = ok(&format!(
            r#"{{"tag_name":"v9.0.0","draft":false,"prerelease":false,"body":"{notes}"}}"#
        ));
        assert!(matches!(ask(answer), Err(Error::Unreachable(_))));
    }

    #[test]
    fn offline_and_silent_servers_are_errors() {
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", closed.local_addr().unwrap());
        drop(closed);
        let soon = Duration::from_millis(300);
        assert!(matches!(
            get(&address, "x", soon),
            Err(Error::Unreachable(_))
        ));
        let silent = Server::start(String::new());
        assert!(matches!(
            get(&silent.address, "x", soon),
            Err(Error::Unreachable(_))
        ));
    }
}
