use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};
use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

use crate::{Error, Result};

/// A new folder that is deleted again with everything in it.
pub struct Folder(PathBuf);

impl Folder {
    /// Fails if there is already something with this name.
    pub fn create(path: PathBuf) -> Result<Self> {
        path.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::create_dir(&path))
            .map_err(Error::Disk)?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // What stays is deleted at the next start.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A verified setup. While it exists nobody can change, move or delete the file, so
/// what is started is what was verified.
pub struct Setup {
    path: PathBuf,
    // In this order: the folder can only be deleted after the file was closed.
    _lock: File,
    folder: Folder,
}

impl Setup {
    /// Locks the file before reading it.
    pub fn verify(folder: Folder, name: &str, checksum: &str) -> Result<Self> {
        let path = folder.path().join(name);
        let mut file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&path)
            .map_err(Error::Disk)?;
        let setup_checksum = sha256(&mut file).map_err(Error::Disk)?;
        let setup = Self {
            path,
            _lock: file,
            folder,
        };
        if setup_checksum == checksum {
            Ok(setup)
        } else {
            Err(Error::Damaged)
        }
    }

    pub fn start(self, arguments: &[&str]) -> Result<()> {
        Command::new(&self.path)
            .args(arguments)
            .current_dir(self.folder.path())
            .spawn()
            .map_err(Error::NoSetup)?;
        // Keeps lock and folder until this app has ended.
        std::mem::forget(self);
        Ok(())
    }
}

/// In lower case, as in `SHA256SUMS.txt`.
fn sha256(file: &mut File) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    fn folder(name: &str) -> Folder {
        let name = format!("maggi-setup-{name}-{}", std::process::id());
        let folder = Folder::create(std::env::temp_dir().join(name)).unwrap();
        fs::write(folder.path().join("setup.exe"), "hello").unwrap();
        folder
    }

    #[test]
    fn a_verified_file_cannot_be_swapped() {
        let setup = Setup::verify(folder("lock"), "setup.exe", HELLO).unwrap();
        let (path, folder) = (setup.path.clone(), setup.folder.path().to_owned());
        assert!(fs::write(&path, "other").is_err());
        assert!(fs::remove_file(&path).is_err());
        assert!(fs::rename(&path, path.with_extension("old")).is_err());
        assert!(fs::rename(&folder, folder.with_extension("old")).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"hello");
        drop(setup);
        assert!(!folder.exists());
    }

    #[test]
    fn a_file_that_does_not_match_is_deleted() {
        let folder = folder("damaged");
        let path = folder.path().to_owned();
        let setup = Setup::verify(folder, "setup.exe", &HELLO.replace('2', "3"));
        assert!(matches!(setup, Err(Error::Damaged)));
        assert!(!path.exists());
    }

    #[test]
    fn a_setup_that_does_not_start_is_deleted() {
        let folder = folder("start");
        let path = folder.path().to_owned();
        // Five letters are no program, so nothing runs here.
        let setup = Setup::verify(folder, "setup.exe", HELLO).unwrap();
        assert!(matches!(setup.start(&["/X"]), Err(Error::NoSetup(_))));
        assert!(!path.exists());
    }
}
