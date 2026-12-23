use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use ureq::http::Uri;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddressError {
    #[error("Enter the address of your Jellyfin server.")]
    Empty,
    #[error("Only http and https addresses are supported.")]
    Scheme,
    #[error("The address must not contain a user name or password.")]
    Credentials,
    #[error("This is not a valid server address.")]
    Invalid,
}

/// Checked base address of a Jellyfin server, without a trailing slash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAddress {
    base: String,
    exposed: bool,
}

impl ServerAddress {
    /// Accepts what people type or copy from the browser: without a scheme,
    /// private addresses get http and everything else https. The path of the web
    /// interface (`/web/#/home`) is dropped.
    pub fn parse(input: &str) -> Result<Self, AddressError> {
        let input = input.trim();
        if input.is_empty() {
            return Err(AddressError::Empty);
        }
        if input.contains('\\') || input.chars().any(|c| c.is_control() || c == ' ') {
            return Err(AddressError::Invalid);
        }
        let (scheme, rest) = match input.split_once("://") {
            Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
            None => (None, input),
        };
        if !matches!(scheme.as_deref(), None | Some("http" | "https")) {
            return Err(AddressError::Scheme);
        }
        let rest = rest.split(['?', '#']).next().unwrap_or_default();
        let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        if authority.contains('@') {
            return Err(AddressError::Credentials);
        }
        if path.split('/').any(|part| part == "..") {
            return Err(AddressError::Invalid);
        }
        let path = without_web_interface(path);
        let uri: Uri = format!("http://{authority}/")
            .parse()
            .map_err(|_| AddressError::Invalid)?;
        let host = uri
            .host()
            .filter(|h| !h.is_empty())
            .ok_or(AddressError::Invalid)?;
        let port_is_broken = authority.rsplit_once(':').is_some_and(|(_, port)| {
            !port.ends_with(']') && port.parse::<u16>().map_or(true, |p| p == 0)
        });
        if port_is_broken {
            return Err(AddressError::Invalid);
        }
        let private = is_private(host);
        let secure = scheme.map_or(!private, |scheme| scheme == "https");
        Ok(Self {
            base: format!(
                "{}://{}{}",
                if secure { "https" } else { "http" },
                authority.to_ascii_lowercase(),
                path.trim_end_matches('/')
            ),
            exposed: !secure && !private,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.base
    }

    /// Set when the password would cross the public internet unencrypted.
    pub fn warning(&self) -> Option<&'static str> {
        self.exposed.then_some(
            "This address uses http outside your own network. Your password and everything you \
             watch can be read along the way. Use https if the server supports it.",
        )
    }
}

/// A server can sit below a path of its own, as in `/jellyfin/web/index.html`.
fn without_web_interface(path: &str) -> &str {
    let lower = path.to_ascii_lowercase();
    let end = lower
        .match_indices("/web")
        .find(|(at, found)| matches!(lower.as_bytes().get(at + found.len()), None | Some(b'/')))
        .map_or(path.len(), |(at, _)| at);
    &path[..end]
}

impl fmt::Display for ServerAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.base)
    }
}

fn is_private(host: &str) -> bool {
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => is_private_v4(ip),
        Ok(IpAddr::V6(ip)) => is_private_v6(ip),
        Err(_) => {
            // A single label can only be resolved inside the local network.
            !host.contains('.')
                || [".local", ".lan", ".home.arpa", ".internal", ".localhost"]
                    .iter()
                    .any(|suffix| host.ends_with(suffix))
        }
    }
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    // 100.64.0.0/10 is used by Tailscale and similar private networks.
    ip.is_private() || ip.is_loopback() || ip.is_link_local() || (a == 100 && b & 0xc0 == 64)
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    ip.to_ipv4_mapped().map_or_else(
        || ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
        is_private_v4,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(input: &str) -> String {
        ServerAddress::parse(input).unwrap().to_string()
    }

    #[test]
    fn completes_and_normalises() {
        assert_eq!(
            parse(" https://Media.Example.com/ "),
            "https://media.example.com"
        );
        assert_eq!(
            parse("https://example.com/Jellyfin//"),
            "https://example.com/Jellyfin"
        );
        assert_eq!(parse("media.example.com"), "https://media.example.com");
        assert_eq!(parse("192.168.1.5:8096"), "http://192.168.1.5:8096");
        assert_eq!(parse("nas:8096"), "http://nas:8096");
        assert_eq!(parse("HTTP://[fd00::1]:8096"), "http://[fd00::1]:8096");
    }

    #[test]
    fn accepts_addresses_copied_from_the_browser() {
        for input in [
            "http://192.168.1.5:8096",
            "192.168.1.5:8096/",
            "192.168.1.5:8096/web",
            "http://192.168.1.5:8096/web/#/home",
            "http://192.168.1.5:8096/web/index.html#!/login.html?serverid=1",
            "192.168.1.5:8096/#/home",
            "http://192.168.1.5:8096/?x=1",
        ] {
            assert_eq!(parse(input), "http://192.168.1.5:8096", "{input}");
        }
        assert_eq!(
            parse("https://example.com/media/web/#/home"),
            "https://example.com/media"
        );
        assert_eq!(
            parse("https://example.com/website"),
            "https://example.com/website"
        );
    }

    #[test]
    fn refuses_everything_that_is_not_a_plain_server_address() {
        let error = |input: &str| ServerAddress::parse(input).unwrap_err();
        assert_eq!(error("  "), AddressError::Empty);
        assert_eq!(error("file:///C:/Windows"), AddressError::Scheme);
        assert_eq!(error("javascript://x"), AddressError::Scheme);
        assert_eq!(
            error("https://user:pw@example.com"),
            AddressError::Credentials
        );
        for input in [
            "https://",
            "https:///path",
            "https://a b",
            "https://a.com:99999",
            "https://a.com:0",
            "https://a.com:",
            "https://a.com/../x",
            "https://a.com\\x",
            "https://a.com\r\nX: y",
        ] {
            assert_eq!(error(input), AddressError::Invalid, "{input}");
        }
    }

    #[test]
    fn warns_only_for_public_http() {
        let warns = |input: &str| ServerAddress::parse(input).unwrap().warning().is_some();
        for input in [
            "http://example.com",
            "http://8.8.8.8:8096",
            "http://100.128.0.1",
            "http://[2001:db8::1]",
        ] {
            assert!(warns(input), "{input}");
        }
        for input in [
            "https://example.com",
            "http://localhost:8096",
            "http://10.0.0.2",
            "http://172.16.3.4",
            "http://100.100.1.1",
            "http://169.254.1.1",
            "http://jellyfin.local",
            "http://nas",
            "http://[::1]:8096",
            "http://[::ffff:192.168.0.1]",
        ] {
            assert!(!warns(input), "{input}");
        }
        // Looks private, is not.
        assert!(warns("http://192.168.1.5.example.com"));
    }
}
