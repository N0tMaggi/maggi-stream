//! Picks audio and subtitle tracks by language.

use maggi_jellyfin::{MediaVersion, SubtitleSelection};

use crate::settings::{Settings, SubtitlePreference};

/// ISO 639-2/B code as Jellyfin writes it, and the other codes files use.
pub const LANGUAGES: [(&str, &[&str]); 15] = [
    ("eng", &["en"]),
    ("ger", &["deu", "de"]),
    ("fre", &["fra", "fr"]),
    ("spa", &["es"]),
    ("ita", &["it"]),
    ("por", &["pt"]),
    ("dut", &["nld", "nl"]),
    ("pol", &["pl"]),
    ("tur", &["tr"]),
    ("rus", &["ru"]),
    ("ukr", &["uk"]),
    ("ara", &["ar"]),
    ("jpn", &["ja"]),
    ("kor", &["ko"]),
    ("chi", &["zho", "zh"]),
];

/// Compares a preferred code with the tag of a track (`de`, `deu`, `de-DE`).
fn matches(preferred: &str, track: Option<&str>) -> bool {
    let tag = track.unwrap_or_default().to_ascii_lowercase();
    let tag = tag.split('-').next().unwrap_or_default();
    LANGUAGES
        .iter()
        .find(|(code, _)| *code == preferred)
        .is_some_and(|(code, others)| tag == *code || others.contains(&tag))
}

/// Audio and subtitle track for a title according to the settings.
pub fn preferred(version: &MediaVersion, settings: &Settings) -> (Option<i64>, SubtitleSelection) {
    let audio = settings.audio_language.as_deref().and_then(|language| {
        version
            .audio
            .iter()
            .find(|track| matches(language, track.language.as_deref()))
            .map(|track| track.index)
    });
    let subtitle = match &settings.subtitle_language {
        SubtitlePreference::File => SubtitleSelection::Automatic,
        SubtitlePreference::Off => SubtitleSelection::Off,
        SubtitlePreference::Language(language) => version
            .subtitles
            .iter()
            .find(|track| !track.is_forced && matches(language, track.language.as_deref()))
            .map_or(SubtitleSelection::Automatic, |track| {
                SubtitleSelection::Track(track.index)
            }),
    };
    (audio, subtitle)
}

#[cfg(test)]
mod tests {
    use maggi_jellyfin::{AudioTrack, SubtitleTrack};

    use super::*;

    fn version() -> MediaVersion {
        let audio = |index, language: &str| AudioTrack {
            index,
            label: String::new(),
            language: Some(language.into()),
            codec: "aac".into(),
            channels: None,
            is_default: false,
            is_external: false,
        };
        let subtitle = |index, language: &str, is_forced| SubtitleTrack {
            index,
            label: String::new(),
            language: Some(language.into()),
            codec: "subrip".into(),
            is_default: false,
            is_forced,
            is_external: false,
            is_text: true,
        };
        MediaVersion {
            id: "v".into(),
            name: String::new(),
            container: None,
            size_bytes: None,
            bitrate: None,
            video: None,
            audio: vec![audio(1, "eng"), audio(2, "de-DE")],
            subtitles: vec![subtitle(3, "deu", true), subtitle(4, "ger", false)],
        }
    }

    #[test]
    fn finds_tracks_by_any_code_and_skips_forced_subtitles() {
        let settings = Settings {
            audio_language: Some("ger".into()),
            subtitle_language: SubtitlePreference::Language("ger".into()),
            ..Default::default()
        };
        assert_eq!(
            preferred(&version(), &settings),
            (Some(2), SubtitleSelection::Track(4))
        );
    }

    #[test]
    fn keeps_the_choice_of_the_file_without_a_match() {
        let settings = Settings {
            audio_language: Some("jpn".into()),
            subtitle_language: SubtitlePreference::Language("jpn".into()),
            ..Default::default()
        };
        assert_eq!(
            preferred(&version(), &settings),
            (None, SubtitleSelection::Automatic)
        );
    }
}
