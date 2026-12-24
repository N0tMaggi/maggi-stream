//! A file in the data folder that only the user can read. The session goes into
//! the keyring of the desktop instead when there is one that is unlocked.
//!
//! Without a keyring the token is protected by the permissions of the file alone:
//! it is not encrypted, so every program of the same user can read it. Nothing
//! here ever asks for the password of a keyring, because that would hold up the
//! start of the app.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::Saved;
use super::keyring::Keyring;
use crate::error::{Error, Result};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    #[serde(flatten)]
    saved: Saved,
    /// The session is in the keyring and not in this file.
    keyring: bool,
}

#[derive(Debug, Clone)]
pub struct SessionStore {
    name: String,
    file: PathBuf,
    use_keyring: bool,
}

impl SessionStore {
    /// `name` separates apps from each other, for example `maggi-stream/desktop`.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            file: data_folder().join(format!("{name}.json")),
            use_keyring: true,
        }
    }

    /// Missing or unreadable entries give the default. A keyring that is locked or
    /// does not answer only costs the session.
    pub fn load(&self) -> Result<Saved> {
        let mut record = self.read()?;
        if record.keyring {
            record.saved.session = self
                .keyring()
                .and_then(|keyring| keyring.load())
                .and_then(|secret| serde_json::from_slice(&secret).ok());
        }
        Ok(record.saved)
    }

    pub fn save(&self, saved: &Saved) -> Result<()> {
        let mut record = Record {
            saved: saved.clone(),
            keyring: false,
        };
        if let Some(session) = &saved.session {
            let secret =
                serde_json::to_vec(session).map_err(|e| Error::Unexpected(e.to_string()))?;
            record.keyring = self
                .keyring()
                .is_some_and(|keyring| keyring.save(&secret).is_some());
            if record.keyring {
                record.saved.session = None;
            }
        } else {
            self.forget_secret();
        }
        self.write(&record).map_err(failed)
    }

    /// Removes everything, including the server address.
    pub fn clear(&self) -> Result<()> {
        self.forget_secret();
        match fs::remove_file(&self.file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(failed(error)),
            _ => Ok(()),
        }
    }

    fn keyring(&self) -> Option<Keyring> {
        self.use_keyring.then(|| Keyring::open(&self.name))?
    }

    /// What a locked keyring keeps is not read again: the file no longer refers to it.
    fn forget_secret(&self) {
        if self.read().is_ok_and(|record| record.keyring)
            && let Some(keyring) = self.keyring()
        {
            keyring.remove();
        }
    }

    fn read(&self) -> Result<Record> {
        match fs::read(&self.file) {
            Ok(text) => Ok(serde_json::from_slice(&text).unwrap_or_default()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Record::default()),
            Err(error) => Err(failed(error)),
        }
    }

    /// The old file stays intact if writing fails half way.
    fn write(&self, record: &Record) -> io::Result<()> {
        if let Some(folder) = self.file.parent() {
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(folder)?;
        }
        let new = self.file.with_extension("new");
        // A file that is already there would keep its permissions.
        let _ = fs::remove_file(&new);
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&new)?
            .write_all(&serde_json::to_vec(record)?)?;
        fs::rename(new, &self.file)
    }
}

fn failed(error: io::Error) -> Error {
    Error::CredentialStore(error.raw_os_error().unwrap_or_default().unsigned_abs())
}

/// `$XDG_DATA_HOME` or `~/.local/share`. Never a folder that other users can write to:
/// without a home it is `/`, where saving fails.
fn data_folder() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(std::env::home_dir()?.join(".local/share")))
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| "/".into())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::super::tests::signed_in;
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn store(name: &str, use_keyring: bool) -> (Self, SessionStore) {
            let id = std::process::id();
            let folder = std::env::temp_dir().join(format!("maggi-store-{name}-{id}"));
            let store = SessionStore {
                name: format!("maggi-stream/test-{name}-{id}"),
                file: folder.join("inner/test.json"),
                use_keyring,
            };
            (Self(folder), store)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_the_user_can_read_the_file() {
        let (_folder, store) = Folder::store("mode", false);
        let saved = signed_in();
        store.save(&saved).unwrap();
        store.save(&saved).unwrap();
        assert_eq!(store.load().unwrap(), saved);
        let mode = |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode();
        assert_eq!(mode(&store.file) & 0o777, 0o600);
        assert_eq!(mode(store.file.parent().unwrap()) & 0o777, 0o700);
    }

    #[test]
    fn a_broken_file_counts_as_empty() {
        let (_folder, store) = Folder::store("broken", false);
        store.save(&signed_in()).unwrap();
        fs::write(&store.file, "{oops").unwrap();
        assert_eq!(store.load().unwrap(), Saved::default());
    }

    #[test]
    #[ignore = "needs an unlocked Secret Service"]
    fn the_keyring_keeps_the_session_out_of_the_file() {
        let (_folder, store) = Folder::store("keyring", true);
        let saved = signed_in();
        store.save(&saved).unwrap();
        store.save(&saved).unwrap();
        let text = fs::read_to_string(&store.file).unwrap();
        assert!(
            text.contains("example.com") && !text.contains("secret"),
            "{text}"
        );
        assert_eq!(store.load().unwrap(), saved);

        let signed_out = Saved {
            session: None,
            ..saved
        };
        store.save(&signed_out).unwrap();
        assert_eq!(store.load().unwrap(), signed_out);
        assert!(store.keyring().unwrap().load().is_none());
    }

    #[test]
    #[ignore = "needs a locked Secret Service"]
    fn a_locked_keyring_leads_to_the_file_at_once() {
        let (_folder, store) = Folder::store("locked", true);
        let start = std::time::Instant::now();
        store.save(&signed_in()).unwrap();
        assert_eq!(store.load().unwrap(), signed_in());
        assert!(start.elapsed().as_secs() < 4);
        assert!(fs::read_to_string(&store.file).unwrap().contains("secret"));
    }
}
