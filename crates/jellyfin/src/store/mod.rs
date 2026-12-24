//! Keeps server address, device id and session between two starts, where the
//! system keeps secrets of its user.

#[cfg(target_os = "linux")]
mod keyring;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use serde::{Deserialize, Serialize};

#[cfg(target_os = "linux")]
pub use self::linux::SessionStore;
#[cfg(windows)]
pub use self::windows::SessionStore;
use crate::session::Session;

/// What an app remembers between starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub server: Option<String>,
    pub device_id: Option<String>,
    pub session: Option<Session>,
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::media::User;
    use crate::session::Token;

    pub fn signed_in() -> Saved {
        Saved {
            server: Some("https://example.com".into()),
            device_id: Some("abc".into()),
            session: Some(Session {
                token: Token::new("secret".into()),
                user: User {
                    id: "1".into(),
                    name: "Ä".into(),
                    avatar_tag: None,
                    can_manage_subtitles: false,
                },
            }),
        }
    }

    #[test]
    fn stores_reads_and_removes() {
        let store = SessionStore::new(&format!("maggi-stream/test-{}", std::process::id()));
        assert_eq!(store.load().unwrap(), Saved::default());
        let saved = signed_in();
        store.save(&saved).unwrap();
        assert_eq!(store.load().unwrap(), saved);
        assert!(!format!("{saved:?}").contains("secret"));
        store.clear().unwrap();
        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), Saved::default());
    }
}
