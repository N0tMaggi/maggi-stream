use maggi_jellyfin::AddressError;
use maggi_together::Problem as GroupProblem;
use maggi_updates::Problem;
use serde::Serialize;

pub type Result<T> = std::result::Result<T, CommandError>;

/// Reaches the page as `{ code, message, detail }`, with the codes of `ApiError`
/// or, from `connect_server`, one that starts with `address-`, or one that starts with
/// `update-` when an update has failed, or one that starts with `captions-` when the model
/// for subtitles could not be loaded, or one that starts with `together-` when a group
/// could not be listed or joined, or `mpv-missing` and `mpv-too-old`. The page has
/// the texts for the codes; `message` is only for logs.
#[derive(Debug, Clone, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
    /// The server address an `address-` code is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl CommandError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

impl From<maggi_jellyfin::Error> for CommandError {
    fn from(error: maggi_jellyfin::Error) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

impl From<maggi_mpv::Error> for CommandError {
    fn from(error: maggi_mpv::Error) -> Self {
        let code = match error {
            maggi_mpv::Error::Missing => "mpv-missing",
            maggi_mpv::Error::TooOld(_) => "mpv-too-old",
            _ => "unknown",
        };
        Self::new(code, error.to_string())
    }
}

impl From<maggi_updates::Error> for CommandError {
    fn from(error: maggi_updates::Error) -> Self {
        let code = match error.problem() {
            None => "update-cancelled",
            Some(Problem::Download) => "update-download",
            Some(Problem::Damaged) => "update-damaged",
            Some(Problem::Disk) => "update-disk",
            Some(Problem::Setup) => "update-setup",
        };
        Self::new(code, error.to_string())
    }
}

#[cfg(windows)]
impl From<maggi_captions::Error> for CommandError {
    fn from(error: maggi_captions::Error) -> Self {
        use maggi_captions::Problem;

        let code = match error.problem() {
            None => "captions-cancelled",
            Some(Problem::Download) => "captions-download",
            Some(Problem::Damaged) => "captions-damaged",
            Some(Problem::Disk) => "captions-disk",
            Some(Problem::Failed) => "unknown",
        };
        Self::new(code, error.to_string())
    }
}

impl From<GroupProblem> for CommandError {
    fn from(problem: GroupProblem) -> Self {
        let code = match problem {
            GroupProblem::NotAllowed => "together-not-allowed",
            GroupProblem::GroupGone => "together-group-gone",
            GroupProblem::NoLibraryAccess => "together-no-library-access",
            GroupProblem::Connection => "together-connection",
            GroupProblem::Unknown => "together-unknown",
        };
        Self::new(code, "The group did not work.")
    }
}

impl From<AddressError> for CommandError {
    fn from(error: AddressError) -> Self {
        let code = match error {
            AddressError::Empty => "address-empty",
            AddressError::Scheme => "address-scheme",
            AddressError::Credentials => "address-credentials",
            AddressError::Invalid => "address-invalid",
        };
        Self::new(code, error.to_string())
    }
}

impl From<tauri::Error> for CommandError {
    fn from(error: tauri::Error) -> Self {
        Self::new("unknown", error.to_string())
    }
}
