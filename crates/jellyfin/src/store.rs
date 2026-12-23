//! Keeps server address, device id and session in the Windows Credential
//! Manager, encrypted by Windows for the signed-in Windows user.

use std::ptr;
use std::slice;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
use windows_sys::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW,
    CredWriteW,
};

use crate::error::{Error, Result};
use crate::session::Session;

/// What an app remembers between starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub server: Option<String>,
    pub device_id: Option<String>,
    pub session: Option<Session>,
}

#[derive(Debug, Clone)]
pub struct SessionStore {
    target: Vec<u16>,
}

impl SessionStore {
    /// `name` separates apps from each other, for example `maggi-stream/desktop`.
    pub fn new(name: &str) -> Self {
        Self {
            target: name
                .encode_utf16()
                .filter(|c| *c != 0)
                .chain(Some(0))
                .collect(),
        }
    }

    /// Missing or unreadable entries give the default.
    pub fn load(&self) -> Result<Saved> {
        let mut found: *mut CREDENTIALW = ptr::null_mut();
        // SAFETY: the target is NUL-terminated, `found` is writable.
        if unsafe { CredReadW(self.target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) } == 0 {
            return match last_error() {
                ERROR_NOT_FOUND => Ok(Saved::default()),
                code => Err(Error::CredentialStore(code)),
            };
        }
        // SAFETY: on success `found` points to a credential that is valid until `CredFree`.
        let saved = unsafe {
            let credential = &*found;
            let blob = if credential.CredentialBlob.is_null() {
                &[][..]
            } else {
                slice::from_raw_parts(
                    credential.CredentialBlob,
                    credential.CredentialBlobSize as usize,
                )
            };
            let saved = serde_json::from_slice(blob).unwrap_or_default();
            CredFree(found.cast());
            saved
        };
        Ok(saved)
    }

    pub fn save(&self, saved: &Saved) -> Result<()> {
        let mut blob = serde_json::to_vec(saved).map_err(|e| Error::Unexpected(e.to_string()))?;
        let mut target = self.target.clone();
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: all pointers refer to buffers that outlive the call.
        if unsafe { CredWriteW(&credential, 0) } == 0 {
            return Err(Error::CredentialStore(last_error()));
        }
        Ok(())
    }

    /// Removes everything, including the server address.
    pub fn clear(&self) -> Result<()> {
        // SAFETY: the target is NUL-terminated.
        if unsafe { CredDeleteW(self.target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
            let code = last_error();
            if code != ERROR_NOT_FOUND {
                return Err(Error::CredentialStore(code));
            }
        }
        Ok(())
    }
}

fn last_error() -> u32 {
    // SAFETY: reads the calling thread's last error.
    unsafe { GetLastError() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::User;
    use crate::session::Token;

    #[test]
    fn stores_reads_and_removes() {
        let store = SessionStore::new(&format!("maggi-stream/test-{}", std::process::id()));
        assert_eq!(store.load().unwrap(), Saved::default());
        let saved = Saved {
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
        };
        store.save(&saved).unwrap();
        assert_eq!(store.load().unwrap(), saved);
        assert!(!format!("{saved:?}").contains("secret"));
        store.clear().unwrap();
        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), Saved::default());
    }
}
