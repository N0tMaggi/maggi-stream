use std::io::Read;
use std::time::Duration;

use ureq::config::RedirectAuthHeaders;
use ureq::http::{Request, Response, header};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Body};

use crate::error::{Error, Result};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(30);
/// A download may take hours, but not without any progress.
const STALL: Duration = Duration::from_secs(30);
const MAX_BODY: u64 = 32 * 1024 * 1024;

pub struct Answer {
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

pub fn agent(user_agent: &str) -> Agent {
    Agent::config_builder()
        .http_status_as_error(false)
        // A redirect could carry the token to another host.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .redirect_auth_headers(RedirectAuthHeaders::Never)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(TOTAL_TIMEOUT))
        .max_idle_connections(6)
        .max_idle_connections_per_host(6)
        .user_agent(user_agent)
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

pub fn send(
    agent: &Agent,
    method: &str,
    url: &str,
    authorization: &str,
    body: Option<Vec<u8>>,
) -> Result<Answer> {
    let request = Request::builder()
        .method(method)
        .uri(url)
        .header(header::AUTHORIZATION, authorization);
    let invalid = |e: ureq::http::Error| Error::Unexpected(e.to_string());
    let sent = match (method, body) {
        ("POST", body) => agent.run(
            request
                .header(header::CONTENT_TYPE, "application/json")
                .body(body.unwrap_or_default())
                .map_err(invalid)?,
        ),
        _ => agent.run(request.body(()).map_err(invalid)?),
    };
    read(sent.map_err(|e| Error::Unreachable(describe(&e)))?)
}

/// A file that is being received.
pub struct Download {
    /// Where the body starts. 0 when the server cannot continue a download.
    pub from: u64,
    /// Bytes of the whole file, if the server says so.
    pub total: Option<u64>,
    pub body: Box<dyn Read + Send>,
}

pub fn download(agent: &Agent, url: &str, authorization: &str, from: u64) -> Result<Download> {
    let request = agent
        .get(url)
        .header(header::AUTHORIZATION, authorization)
        .header(header::ACCEPT_ENCODING, "identity")
        .header(header::RANGE, format!("bytes={from}-"))
        .config()
        .timeout_global(None)
        .timeout_recv_response(Some(STALL))
        .timeout_per_read(Some(STALL))
        .build();
    let response = request
        .call()
        .map_err(|e| Error::Unreachable(describe(&e)))?;
    check(&response)?;
    let continues = response.status().as_u16() == 206;
    let total = if continues {
        // bytes 100-199/200
        text(&response, header::CONTENT_RANGE)
            .and_then(|range| range.rsplit_once('/')?.1.parse().ok())
    } else {
        text(&response, header::CONTENT_LENGTH).and_then(|length| length.parse().ok())
    };
    Ok(Download {
        from: if continues { from } else { 0 },
        total,
        body: Box::new(response.into_body().into_reader()),
    })
}

fn text(response: &Response<Body>, name: header::HeaderName) -> Option<String> {
    let value = response.headers().get(name)?;
    value.to_str().ok().map(str::to_owned)
}

fn check(response: &Response<Body>) -> Result<()> {
    let status = response.status();
    if status.is_redirection() {
        let target = text(response, header::LOCATION).unwrap_or_default();
        return Err(Error::Redirected(target));
    }
    if !status.is_success() {
        return Err(Error::from_status(status.as_u16()));
    }
    Ok(())
}

fn read(response: Response<Body>) -> Result<Answer> {
    check(&response)?;
    let content_type = text(&response, header::CONTENT_TYPE);
    let body = response
        .into_body()
        .into_with_config()
        .limit(MAX_BODY)
        .read_to_vec()
        .map_err(|e| Error::Unreachable(describe(&e)))?;
    Ok(Answer { content_type, body })
}

fn describe(error: &ureq::Error) -> String {
    match error {
        ureq::Error::HostNotFound => "the host name is unknown".into(),
        ureq::Error::ConnectionFailed => "the connection failed".into(),
        ureq::Error::Timeout(_) => "it takes too long to answer".into(),
        ureq::Error::Io(e) => e.to_string(),
        ureq::Error::NativeTls(_) => "the secure connection failed, check the certificate".into(),
        other => other.to_string(),
    }
}

/// Percent-encodes everything except unreserved characters.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Builds `?a=b&c=d`, or nothing when there are no parameters.
pub fn search(parameters: &[(String, String)]) -> String {
    let pairs: Vec<String> = parameters
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect();
    if pairs.is_empty() {
        String::new()
    } else {
        format!("?{}", pairs.join("&"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_queries() {
        assert_eq!(
            search(&[("a b".into(), "ä&=".into()), ("c".into(), "1,2".into())]),
            "?a%20b=%C3%A4%26%3D&c=1%2C2"
        );
        assert_eq!(search(&[]), "");
    }
}
