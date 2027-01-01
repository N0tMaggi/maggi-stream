//! Everything a user reads, in English and German. Every text is a field of
//! [`Text`], so a missing translation does not compile.

#[cfg(test)]
mod contract;
mod de;
mod en;
mod errors;
mod picture;

pub use errors::{
    address_error, address_warning, connect_error, server_error, sign_in_error, together_problem,
};
use serde::{Deserialize, Serialize};

use crate::ui::speaks_german;

pub use picture::{ControlText, PictureText};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "de")]
    German,
}

impl Language {
    pub fn of_system() -> Self {
        if speaks_german() {
            Self::German
        } else {
            Self::English
        }
    }

    pub fn text(self) -> &'static Text {
        match self {
            Self::English => &en::TEXT,
            Self::German => &de::TEXT,
        }
    }
}

type Format1 = fn(&str) -> String;
type Count = fn(u32) -> String;

pub struct Text {
    pub picture: PictureText,

    // Sign-in
    pub connect_hint: &'static str,
    pub server_address: &'static str,
    pub address_example: &'static str,
    pub connect: &'static str,
    pub connecting: &'static str,
    pub connect_anyway: &'static str,
    pub sign_in_hint: Format1,
    pub username: &'static str,
    pub password: &'static str,
    pub sign_in: &'static str,
    pub signing_in: &'static str,
    pub other_server: &'static str,

    // Navigation
    pub home: &'static str,
    pub settings: &'static str,
    pub sign_out: &'static str,
    pub search: &'static str,
    pub back: &'static str,
    pub minimize: &'static str,
    pub maximize: &'static str,
    pub restore: &'static str,
    pub close: &'static str,

    // Browsing
    pub continue_watching: &'static str,
    pub next_up: &'static str,
    pub latest_in: Format1,
    pub time_left: Format1,
    pub no_libraries: &'static str,
    pub nothing_found: &'static str,
    pub nothing_found_hint: &'static str,
    pub search_hint: &'static str,
    pub titles: Count,
    pub sort_by: &'static str,
    pub sort_name: &'static str,
    pub sort_added: &'static str,
    pub sort_released: &'static str,
    pub sort_rating: &'static str,
    pub unplayed: &'static str,
    pub favorites: &'static str,
    pub play: &'static str,
    pub play_item: Format1,
    pub resume: &'static str,
    pub resume_at: Format1,
    pub start_over: &'static str,
    pub details: &'static str,
    pub favorite: &'static str,
    pub played: &'static str,
    pub episodes: &'static str,
    /// As in `S1 E3`.
    pub episode_letter: char,
    pub no_episodes: &'static str,
    pub similar: &'static str,
    pub rating: Format1,
    pub loading: &'static str,
    pub retry: &'static str,
    pub load_failed: &'static str,

    // Player
    pub pause: &'static str,
    pub back_10: &'static str,
    pub forward_10: &'static str,
    pub next_episode: &'static str,
    pub next_episode_in: Count,
    pub cancel: &'static str,
    pub watch_again: &'static str,
    pub close_player: &'static str,
    pub mute: &'static str,
    pub unmute: &'static str,
    pub audio: &'static str,
    pub subtitles: &'static str,
    pub audio_and_subtitles: &'static str,
    pub speed: &'static str,
    pub quality: &'static str,
    pub version: &'static str,
    pub playback: &'static str,
    pub fullscreen: &'static str,
    pub leave_fullscreen: &'static str,
    pub pop_out: &'static str,
    pub off: &'static str,
    pub on: &'static str,
    pub playback_failed: &'static str,
    pub player_failed: &'static str,
    pub mpv_missing: &'static str,
    pub shortcuts: &'static str,
    pub shortcut_labels: [&'static str; crate::player::shortcuts::COUNT],
    pub change_not_saved: &'static str,
    pub settings_not_saved: &'static str,
    pub update_available: Format1,
    pub installed_version: Format1,
    pub stretched: &'static str,
    pub update_installable: Format1,
    pub update_download: &'static str,
    pub update_now: &'static str,
    /// Gets the percent.
    pub update_downloading: Format1,
    pub update_ready: &'static str,
    pub update_install: &'static str,
    pub update_installing: &'static str,
    pub update_failed: &'static str,
    pub update_damaged: &'static str,
    pub update_not_stored: &'static str,
    pub update_not_started: &'static str,
    pub update_later: &'static str,
    pub update_not_opened: &'static str,
    pub installed_hint: &'static str,
    pub check_now: &'static str,
    pub checking: &'static str,
    pub up_to_date: &'static str,
    pub check_failed: &'static str,
    pub check_updates: &'static str,
    pub check_updates_hint: &'static str,
    pub space_key: &'static str,
    pub statistics: &'static str,
    /// Source, output, dropped frames, time per frame.
    pub stat_labels: [&'static str; 4],

    // Picture
    pub picture_settings: &'static str,
    pub preset: &'static str,
    pub changed: &'static str,
    pub compare: &'static str,
    pub original: &'static str,
    pub enhanced: &'static str,
    pub original_size: Format1,
    pub original_size_help: Format1,
    pub calculated_size_help: fn(&str, &str) -> String,
    pub reset_picture: &'static str,
    pub explain: &'static str,
    pub needs_custom: &'static str,
    pub needs_custom_or_rtx: &'static str,
    pub needs_sharpen: &'static str,
    pub needs_grain: &'static str,
    pub no_rtx: &'static str,
    pub no_hdr: &'static str,

    // Settings
    pub general: &'static str,
    pub language: &'static str,
    pub language_hint: &'static str,
    pub language_auto: &'static str,
    pub account: &'static str,
    pub signed_in_as: Format1,
    pub autoplay: &'static str,
    pub autoplay_hint: &'static str,
    pub audio_language: &'static str,
    pub audio_language_hint: &'static str,
    pub subtitle_language_hint: &'static str,
    pub as_in_file: &'static str,
    pub quality_hint: &'static str,
    pub original_quality: &'static str,
    pub up_to: Format1,
    pub picture_hint: &'static str,
    pub stored_here: &'static str,
    /// Names of the entries in [`crate::player::tracks::LANGUAGES`].
    pub track_languages: [&'static str; crate::player::tracks::LANGUAGES.len()],
    pub decimal_separator: char,
    /// Unit of a bitrate.
    pub megabits: &'static str,

    // Episodes that are loaded early
    pub preload_next: &'static str,
    pub preload_next_hint: &'static str,
    pub preload_needs_original: &'static str,
    pub preload_episodes: fn(usize) -> String,
    pub preload_space: &'static str,
    pub preload_used: Format1,
    pub preload_unused: &'static str,
    pub preload_clear: &'static str,
    pub preload_clear_hint: &'static str,
    pub preload_season: &'static str,
    pub preload_starting: &'static str,
    /// How many are done, and of how many.
    pub preload_loaded: fn(usize, usize) -> String,
    pub preload_remove: &'static str,
    pub preload_here: &'static str,
    pub preload_loading: fn(u8) -> String,
    pub preload_no_space: &'static str,
    pub preload_no_connection: &'static str,
    pub preload_no_disk: &'static str,

    // Watching together
    pub together: &'static str,
    pub together_hint: &'static str,
    /// Gets the name of the user.
    pub together_group_name: Format1,
    pub together_create: &'static str,
    pub together_creating: &'static str,
    pub together_groups: &'static str,
    pub together_refresh: &'static str,
    pub together_none: &'static str,
    pub together_join: &'static str,
    pub together_joining: &'static str,
    pub together_people: &'static str,
    /// Somebody with more than one device in the group.
    pub together_devices: fn(&str, u32) -> String,
    pub together_idle: &'static str,
    pub together_waiting: &'static str,
    pub together_paused: &'static str,
    pub together_playing: &'static str,
    pub together_lost: &'static str,
    pub together_without_you: &'static str,
    pub together_start: &'static str,
    pub together_follow: &'static str,
    pub together_leave: &'static str,
    pub together_joined: Format1,
    pub together_left: Format1,
    pub together_not_allowed: &'static str,
    pub together_gone: &'static str,
    pub together_no_access: &'static str,
    pub together_no_connection: &'static str,
    pub together_unknown: &'static str,

    // Errors
    pub address_empty: &'static str,
    pub address_scheme: &'static str,
    pub address_credentials: &'static str,
    pub address_invalid: &'static str,
    pub address_exposed: &'static str,
    pub no_answer: Format1,
    pub no_answer_https: Format1,
    pub not_jellyfin: Format1,
    pub redirected: Format1,
    pub wrong_password: &'static str,
    pub session_ended: &'static str,
    pub forbidden: &'static str,
    pub not_found: &'static str,
    pub rate_limited: &'static str,
    pub unreachable: &'static str,
    pub unexpected: &'static str,
    pub credential_store: &'static str,
}

#[cfg(test)]
mod tests {
    use maggi_mpv::enhance::built_in_presets;

    use super::*;

    #[test]
    fn a_group_is_named_after_its_user() {
        let name = |language: Language, user| (language.text().together_group_name)(user);
        assert_eq!(name(Language::German, "Mia"), "Mias Gruppe");
        assert_eq!(name(Language::German, "Jonas"), "Jonas’ Gruppe");
        assert_eq!(name(Language::German, "Max"), "Max’ Gruppe");
        assert_eq!(name(Language::German, ""), "Gruppe");
        assert_eq!(name(Language::English, "Jonas"), "Jonas’s group");
        assert_eq!(name(Language::English, ""), "Group");
    }

    #[test]
    fn presets_have_a_text_in_both_languages() {
        for language in [Language::English, Language::German] {
            let ids: Vec<_> = built_in_presets().iter().map(|p| p.id).collect();
            let texts: Vec<_> = language
                .text()
                .picture
                .presets
                .iter()
                .map(|p| p.id)
                .collect();
            assert_eq!(ids, texts);
        }
    }
}
