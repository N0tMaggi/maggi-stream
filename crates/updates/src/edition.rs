/// The two apps of a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    Standard,
    Lite,
}

impl Edition {
    /// Starts the names of the files in a release.
    pub(crate) const fn product(self) -> &'static str {
        match self {
            Self::Standard => "maggi-stream",
            Self::Lite => "maggi-stream-lite",
        }
    }
}
