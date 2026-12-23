pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Your sign-in is no longer valid.")]
    Unauthorized,
    #[error("You are not allowed to do this.")]
    Forbidden,
    #[error("The server does not have this item.")]
    NotFound,
    #[error("Too many attempts. Try again later.")]
    RateLimited,
    #[error("The server cannot be reached: {0}")]
    Unreachable(String),
    #[error("The server redirects to {0}. Enter that address instead.")]
    Redirected(String),
    #[error("The server sent an unexpected answer ({0}).")]
    Unexpected(String),
    #[error("The Windows Credential Manager reported error {0}.")]
    CredentialStore(u32),
}

impl Error {
    /// Matches the codes of `ApiError` in `packages/core/src/media.ts`.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::NotFound => "not-found",
            Self::RateLimited => "rate-limited",
            Self::Unreachable(_) | Self::Redirected(_) => "unreachable",
            Self::Unexpected(_) | Self::CredentialStore(_) => "unknown",
        }
    }

    pub(crate) fn from_status(status: u16) -> Self {
        match status {
            401 => Self::Unauthorized,
            403 => Self::Forbidden,
            404 => Self::NotFound,
            429 => Self::RateLimited,
            502..=504 => Self::Unreachable(format!("status {status}")),
            _ => Self::Unexpected(format!("status {status}")),
        }
    }
}
