use std::io;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("mpv could not be started: {0}")]
    Spawn(#[source] io::Error),
    #[error("mpv is not installed")]
    Missing,
    #[error("mpv {0} is too old")]
    TooOld(String),
    #[error("mpv found no way to show video")]
    NoOutput,
    #[error("mpv did not open its control pipe in time")]
    ConnectTimeout,
    #[error("mpv is no longer running")]
    Closed,
    #[error("mpv did not answer in time")]
    Timeout,
    #[error("mpv rejected `{command}`: {reason}")]
    Command { command: String, reason: String },
    #[error("mpv sent a message larger than the allowed size")]
    Oversized,
    /// mpv writes every property change to its log file, header values included.
    #[error("request headers cannot be used while an mpv log file is active")]
    HeadersWithLogFile,
    #[error("invalid argument: {0}")]
    InvalidArgument(&'static str),
    #[error(transparent)]
    Io(#[from] io::Error),
}
