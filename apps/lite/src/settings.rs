//! What the app remembers besides the sign-in, in a small JSON file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use maggi_mpv::enhance::EnhanceSettings;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::player::tracks;
use crate::text::Language;

const FILE: &str = "settings.json";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Settings {
    /// `None` follows the system.
    pub language: Option<Language>,
    pub picture: Picture,
    pub autoplay_next: bool,
    pub check_updates: bool,
    /// Entry of [`tracks::LANGUAGES`], `None` keeps the choice of the file.
    pub audio_language: Option<String>,
    pub subtitle_language: SubtitlePreference,
    /// Bits per second, `None` for the original file.
    pub max_bitrate: Option<u64>,
    pub volume: f64,
    pub muted: bool,
    /// One of [`PRELOAD_EPISODES`].
    pub preload_episodes: usize,
    /// One of [`PRELOAD_GIGABYTES`].
    pub preload_gigabytes: u64,
}

/// How many of the next episodes can be loaded early, and the space they may take up.
pub const PRELOAD_EPISODES: [usize; 4] = [0, 1, 2, 3];
pub const PRELOAD_GIGABYTES: [u64; 5] = [10, 20, 50, 100, 200];
pub const GIGABYTE: u64 = 1 << 30;

/// The picture and the preset it started from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Picture {
    pub preset: Option<String>,
    pub values: EnhanceSettings,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            preset: Some("original".into()),
            values: EnhanceSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitlePreference {
    #[default]
    File,
    Off,
    Language(String),
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            picture: Picture::default(),
            autoplay_next: true,
            check_updates: true,
            audio_language: None,
            subtitle_language: SubtitlePreference::File,
            max_bitrate: None,
            volume: 1.0,
            muted: false,
            preload_episodes: 0,
            preload_gigabytes: 20,
        }
    }
}

impl Settings {
    /// Takes over what is usable, everything else gets its default.
    fn parse(input: &Value) -> Self {
        fn read<T: for<'a> Deserialize<'a>>(input: &Value, key: &str) -> Option<T> {
            T::deserialize(input.get(key)?).ok()
        }
        let default = Self::default();
        let known = |code: &String| tracks::LANGUAGES.iter().any(|(c, _)| c == code);
        Self {
            language: read(input, "language"),
            picture: input
                .get("picture")
                .map_or(default.picture, |picture| Picture {
                    preset: read(picture, "preset"),
                    values: EnhanceSettings::sanitize(&picture["values"]),
                }),
            autoplay_next: read(input, "autoplay_next").unwrap_or(default.autoplay_next),
            check_updates: read(input, "check_updates").unwrap_or(default.check_updates),
            audio_language: read(input, "audio_language").filter(known),
            subtitle_language: read(input, "subtitle_language")
                .filter(|s| !matches!(s, SubtitlePreference::Language(code) if !known(code)))
                .unwrap_or_default(),
            max_bitrate: read(input, "max_bitrate").filter(|rate| *rate > 0),
            volume: read(input, "volume")
                .filter(|volume| (0.0..=1.0).contains(volume))
                .unwrap_or(default.volume),
            muted: read(input, "muted").unwrap_or_default(),
            preload_episodes: read(input, "preload_episodes")
                .filter(|count| PRELOAD_EPISODES.contains(count))
                .unwrap_or(default.preload_episodes),
            preload_gigabytes: read(input, "preload_gigabytes")
                .filter(|size| PRELOAD_GIGABYTES.contains(size))
                .unwrap_or(default.preload_gigabytes),
        }
    }
}

/// Settings with the folder they are kept in.
pub struct Store {
    pub settings: Settings,
    folder: PathBuf,
}

impl Store {
    /// A missing or broken file gives the defaults.
    pub fn open(folder: PathBuf) -> Self {
        let settings = fs::read(folder.join(FILE))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .map(|value| Settings::parse(&value))
            .unwrap_or_default();
        Self { settings, folder }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The old file stays intact if writing fails half way.
    pub fn save(&self) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let new = self.folder.join("settings.new");
        fs::write(&new, serde_json::to_vec_pretty(&self.settings)?)?;
        fs::rename(new, self.folder.join(FILE))
    }
}

/// `%LOCALAPPDATA%\maggi-stream-lite`.
#[cfg(windows)]
pub fn folder() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("maggi-stream-lite")
}

/// `~/.config/maggi-stream-lite`, or below `$XDG_CONFIG_HOME`. Never in a folder that other
/// users can write to: without a home it is below `/`, where saving fails.
#[cfg(target_os = "linux")]
pub fn folder() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(std::env::home_dir()?.join(".config")))
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| "/".into())
        .join("maggi-stream-lite")
}

/// For episodes that are loaded early, below [`folder`].
#[cfg(windows)]
pub fn films_folder() -> PathBuf {
    folder().join("episodes")
}

/// `~/.local/share/maggi-stream-lite/episodes`, or below `$XDG_DATA_HOME`. Settings are often
/// part of a backup, films should not be.
#[cfg(target_os = "linux")]
pub fn films_folder() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(std::env::home_dir()?.join(".local/share")))
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| "/".into())
        .join("maggi-stream-lite/episodes")
}

#[cfg(test)]
mod tests {
    use maggi_mpv::enhance::TargetResolution;
    use serde_json::json;

    use super::*;

    #[test]
    fn survives_a_round_trip() {
        let mut settings = Settings {
            language: Some(Language::German),
            audio_language: Some("ger".into()),
            subtitle_language: SubtitlePreference::Language("eng".into()),
            max_bitrate: Some(8_000_000),
            volume: 0.35,
            preload_episodes: 2,
            preload_gigabytes: 100,
            ..Default::default()
        };
        settings.picture.values.sharpen = 40.0;
        let json = serde_json::to_value(&settings).unwrap();
        assert_eq!(Settings::parse(&json), settings);
    }

    #[test]
    fn broken_values_fall_back_one_by_one() {
        let settings = Settings::parse(&json!({
            "language": "xx", "volume": 7, "audio_language": "klingon", "max_bitrate": 0,
            "autoplay_next": false, "subtitle_language": 3,
            "preload_episodes": 9, "preload_gigabytes": "a lot",
            "picture": { "preset": 5, "values": { "sharpen": 900, "engine": "custom" } },
        }));
        assert!(!settings.autoplay_next);
        assert_eq!(settings.picture.values.sharpen, 100.0);
        assert_eq!(settings.picture.preset, None);
        let default = Settings::default();
        assert_eq!(settings.volume, default.volume);
        assert_eq!(settings.language, None);
        assert_eq!(settings.audio_language, None);
        assert_eq!(settings.max_bitrate, None);
        assert_eq!(settings.preload_episodes, 0);
        assert_eq!(settings.preload_gigabytes, 20);
        assert_eq!(settings.subtitle_language, SubtitlePreference::File);
        assert_eq!(Settings::parse(&json!(null)), default);
    }

    #[test]
    fn converts_the_render_scale_of_older_versions() {
        let read = |values| {
            Settings::parse(&json!({ "picture": { "preset": "sharp", "values": values } })).picture
        };
        let mut old = serde_json::to_value({
            let mut picture = Picture::default();
            picture.apply_preset("sharp");
            picture.values
        })
        .unwrap();
        old.as_object_mut().unwrap().remove("targetResolution");
        old["renderScale"] = json!(1.5);
        assert!(!read(old.clone()).is_changed());
        old["renderScale"] = json!(0.5);
        let picture = read(old);
        assert_eq!(picture.values.target_resolution, TargetResolution::FullHd);
        assert_eq!(picture.values.sharpen, 60.0);
    }

    #[test]
    fn writes_and_reads_a_file() {
        let folder = std::env::temp_dir().join(format!("maggi-lite-test-{}", std::process::id()));
        let mut store = Store::open(folder.clone());
        assert_eq!(store.settings, Settings::default());
        store.settings.muted = true;
        store.save().unwrap();
        store.save().unwrap();
        assert!(Store::open(folder.clone()).settings.muted);
        fs::remove_dir_all(folder).unwrap();
    }
}
