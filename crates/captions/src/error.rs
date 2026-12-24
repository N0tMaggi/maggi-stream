use std::io;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the model could not be downloaded: {0}")]
    Unreachable(String),
    #[error("the download was refused with status {0}")]
    Refused(u16),
    #[error("the server gave an unexpected answer")]
    Unexpected,
    #[error("the downloaded model is damaged")]
    Damaged,
    #[error("the download was cancelled")]
    Cancelled,
    #[error("the model could not be stored: {0}")]
    Disk(io::Error),
    #[error("the helper process failed: {0}")]
    Helper(io::Error),
    #[error("the speech engine failed: {0}")]
    Engine(#[from] transcribe_cpp::Error),
    #[error("the sound of the film could not be read: {0}")]
    Sound(String),
}

/// What a person can do something about. The page has a text for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Download,
    Damaged,
    Disk,
    Failed,
}

impl Error {
    /// `None` when the person has cancelled.
    pub fn problem(&self) -> Option<Problem> {
        Some(match self {
            Self::Cancelled => return None,
            Self::Unreachable(_) | Self::Refused(_) | Self::Unexpected => Problem::Download,
            Self::Damaged => Problem::Damaged,
            Self::Disk(_) => Problem::Disk,
            Self::Helper(_) | Self::Engine(_) | Self::Sound(_) => Problem::Failed,
        })
    }
}
