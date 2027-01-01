//! The connection on which the server sends messages by itself.

use std::cell::Cell;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::rc::Rc;
use std::time::Duration;

use tungstenite::client::IntoClientRequest;
use tungstenite::handshake::HandshakeError;
use tungstenite::http::{HeaderValue, Uri, header};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use crate::client::Client;
use crate::error::{Error, Result};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
/// For the handshake, and for everything that is written.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);
/// Far more than a queue of a thousand titles needs.
const MAX_MESSAGE: usize = 4 * 1024 * 1024;
const BUFFER: usize = 16 * 1024;

/// Belongs to one thread. Nothing can wake it from outside, so read with short waits.
pub struct Socket {
    inner: WebSocket<MaybeTlsStream<Wire>>,
    tcp: TcpStream,
}

impl Client {
    /// Connects with the same address, TLS and `Authorization` header as every other call, so
    /// that the server sees the same session. The token is never part of the address.
    ///
    /// A proxy from the environment (`HTTPS_PROXY` and the like) is not used here, unlike for
    /// the other calls.
    pub fn open_socket(&self) -> Result<Socket> {
        let uri = socket_uri(self.server())?;
        let tcp = connect(&uri)?;
        let wait = |e: io::Error| Error::Unreachable(e.to_string());
        tcp.set_read_timeout(Some(ANSWER_TIMEOUT)).map_err(wait)?;
        tcp.set_write_timeout(Some(ANSWER_TIMEOUT)).map_err(wait)?;
        tcp.set_nodelay(true).map_err(wait)?;

        let mut request = uri.into_client_request().map_err(describe)?;
        let invalid = |_| Error::Unexpected("invalid header".into());
        let mut authorization = HeaderValue::from_str(&self.authorization()).map_err(invalid)?;
        authorization.set_sensitive(true);
        let headers = request.headers_mut();
        headers.insert(header::AUTHORIZATION, authorization);
        let user_agent = HeaderValue::from_str(&self.user_agent()).map_err(invalid)?;
        headers.insert(header::USER_AGENT, user_agent);

        let config = WebSocketConfig::default()
            .read_buffer_size(BUFFER)
            .max_message_size(Some(MAX_MESSAGE))
            .max_frame_size(Some(MAX_MESSAGE));
        let connected = Rc::new(Cell::new(false));
        let wire = Wire {
            tcp: tcp.try_clone().map_err(wait)?,
            connected: Rc::clone(&connected),
        };
        // Does not follow redirects, unlike `tungstenite::connect`.
        let (inner, _) = tungstenite::client_tls_with_config(request, wire, Some(config), None)
            .map_err(|e| match e {
                HandshakeError::Failure(e) => describe(e),
                HandshakeError::Interrupted(_) => too_slow(),
            })?;
        connected.set(true);
        Ok(Socket { inner, tcp })
    }
}

impl Socket {
    /// The next text message, `None` if there is none in this time. After an error the
    /// connection is over.
    pub fn read(&mut self, wait: Duration) -> Result<Option<String>> {
        self.tcp
            .set_read_timeout(Some(wait.max(Duration::from_millis(1))))
            .map_err(|e| Error::Unreachable(e.to_string()))?;
        match self.inner.read() {
            Ok(Message::Text(text)) => Ok(Some(text.as_str().to_owned())),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(describe(e)),
        }
    }

    pub fn send(&mut self, text: String) -> Result<()> {
        self.inner.send(Message::text(text)).map_err(describe)
    }

    pub fn close(mut self) {
        let _ = self.inner.close(None);
        let _ = self.inner.flush();
    }
}

/// Gives running out of time the meaning that the layers above need.
struct Wire {
    tcp: TcpStream,
    /// Shared with the function that connects. Before that, waiting too long is an error:
    /// the TLS layer does not expect to be interrupted there. After that it is normal.
    connected: Rc<Cell<bool>>,
}

impl Wire {
    fn meaning(&self, error: io::Error) -> io::Error {
        // Windows and Linux use different words for a timeout.
        match error.kind() {
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut if self.connected.get() => {
                io::ErrorKind::WouldBlock.into()
            }
            io::ErrorKind::WouldBlock => io::ErrorKind::TimedOut.into(),
            _ => error,
        }
    }
}

impl Read for Wire {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.tcp.read(buffer).map_err(|e| self.meaning(e))
    }
}

impl Write for Wire {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.tcp.write(buffer).map_err(|e| {
            // Nothing could be sent for a long time: this connection is dead.
            if e.kind() == io::ErrorKind::WouldBlock {
                io::ErrorKind::TimedOut.into()
            } else {
                e
            }
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}

/// `http://host/base` becomes `ws://host/base/socket`.
fn socket_uri(base: &str) -> Result<Uri> {
    // Checked addresses start with http:// or https://.
    let rest = base
        .strip_prefix("http")
        .ok_or_else(|| Error::Unexpected("invalid address".into()))?;
    format!("ws{rest}/socket")
        .parse()
        .map_err(|_| Error::Unexpected("invalid address".into()))
}

fn connect(uri: &Uri) -> Result<TcpStream> {
    let secure = uri.scheme_str() == Some("wss");
    let host = uri.host().unwrap_or_default();
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
    let addresses = (host, port)
        .to_socket_addrs()
        .map_err(|_| Error::Unreachable("the host name is unknown".into()))?;
    let mut failure = Error::Unreachable("the host name is unknown".into());
    for address in addresses {
        match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            Ok(tcp) => return Ok(tcp),
            Err(_) => failure = Error::Unreachable("the connection failed".into()),
        }
    }
    Err(failure)
}

fn too_slow() -> Error {
    Error::Unreachable("it takes too long to answer".into())
}

fn describe(error: tungstenite::Error) -> Error {
    match error {
        tungstenite::Error::Http(answer) => {
            let target = answer.headers().get(header::LOCATION);
            match target.and_then(|target| target.to_str().ok()) {
                Some(target) if answer.status().is_redirection() => {
                    Error::Redirected(target.to_owned())
                }
                _ => Error::from_status(answer.status().as_u16()),
            }
        }
        tungstenite::Error::Io(e) if e.kind() == io::ErrorKind::TimedOut => too_slow(),
        tungstenite::Error::Io(e) => Error::Unreachable(e.to_string()),
        tungstenite::Error::Tls(_) => {
            Error::Unreachable("the secure connection failed, check the certificate".into())
        }
        tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed => {
            Error::Unreachable("the connection was closed".into())
        }
        other => Error::Unexpected(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_keeps_its_base_path() {
        let uri = |base: &str| socket_uri(base).unwrap().to_string();
        assert_eq!(uri("http://nas:8096"), "ws://nas:8096/socket");
        assert_eq!(
            uri("https://a.example/media"),
            "wss://a.example/media/socket"
        );
    }
}
