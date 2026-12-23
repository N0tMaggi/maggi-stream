use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};

use crate::Version;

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

    /// The name in the list of installed apps.
    const fn title(self) -> &'static str {
        match self {
            Self::Standard => "maggi-stream",
            Self::Lite => "maggi-stream Lite",
        }
    }

    pub(crate) fn setup_name(self, version: Version) -> String {
        format!("{}-{version}-windows-x64-setup.exe", self.product())
    }

    /// Without questions, and the app runs again afterwards. The setup made by Tauri gets
    /// what Tauri's own updater passes, the other flag belongs to `apps/lite/installer.nsi`.
    pub(crate) const fn setup_arguments(self) -> &'static [&'static str] {
        match self {
            Self::Standard => &["/P", "/UPDATE", "/R", "/ARGS"],
            Self::Lite => &["/UPDATE"],
        }
    }

    /// Whether the running program is the one the setup has installed.
    pub(crate) fn is_installed_copy(self) -> bool {
        let running = std::env::current_exe().ok();
        let running = running.as_deref().and_then(Path::parent);
        running
            .zip(install_location(self.title()))
            .is_some_and(|(running, installed)| same_folder(running, &installed))
    }
}

fn same_folder(a: &Path, b: &Path) -> bool {
    a.canonicalize()
        .is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
}

fn install_location(title: &str) -> Option<PathBuf> {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide(&format!(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{title}"
    ));
    let value = wide("InstallLocation");
    let mut text = vec![0_u16; 1024];
    let mut bytes = u32::try_from(text.len() * 2).ok()?;
    // SAFETY: The names end with a zero, `bytes` is the size of `text`.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let text = String::from_utf16_lossy(text.split(|unit| *unit == 0).next()?);
    // Tauri's setup writes the folder in quotes.
    let folder = text.trim_matches('"');
    (!folder.is_empty()).then(|| folder.into())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn compares_folders_and_not_their_spelling() {
        let folder = std::env::temp_dir();
        let shouted = PathBuf::from(folder.to_str().unwrap().to_uppercase());
        assert!(same_folder(&folder, &shouted));
        assert!(!same_folder(&folder, folder.parent().unwrap()));
        assert!(!same_folder(&folder, Path::new("")));
        assert!(!same_folder(
            &folder.join("missing"),
            &folder.join("missing")
        ));
    }

    #[test]
    fn a_program_the_setup_did_not_install_is_portable() {
        assert_eq!(install_location("maggi-stream that nobody installed"), None);
        assert!(!Edition::Standard.is_installed_copy());
        assert!(!Edition::Lite.is_installed_copy());
    }

    /// The test on GitHub has to run the setup exactly as the apps do.
    #[test]
    fn the_installer_test_uses_the_same_arguments() {
        let script = include_str!("../../../tools/try-installers.ps1");
        for edition in [Edition::Standard, Edition::Lite] {
            let arguments = format!("'{}'", edition.setup_arguments().join(" "));
            assert!(script.contains(&arguments), "{arguments}");
        }
    }
}
