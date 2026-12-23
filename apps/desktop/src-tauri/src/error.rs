use maggi_jellyfin::AddressError;
use serde::Serialize;

pub type Result<T> = std::result::Result<T, CommandError>;

/// Reaches the page as `{ code, message }` with the codes of `ApiError`.
#[derive(Debug, Clone, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl CommandError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl From<maggi_jellyfin::Error> for CommandError {
    fn from(error: maggi_jellyfin::Error) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

impl From<maggi_mpv::Error> for CommandError {
    fn from(error: maggi_mpv::Error) -> Self {
        Self::new("unknown", error.to_string())
    }
}

impl From<AddressError> for CommandError {
    fn from(error: AddressError) -> Self {
        Self::new("unknown", error.to_string())
    }
}

impl From<tauri::Error> for CommandError {
    fn from(error: tauri::Error) -> Self {
        Self::new("unknown", error.to_string())
    }
}
