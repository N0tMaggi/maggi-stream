use maggi_jellyfin::SortBy;
use serde_json::Value;

use super::browse::Route;
use crate::gfx::Rect;
use crate::menu::Menu;
use crate::settings::SubtitlePreference;
use crate::text::Language;
use crate::ui::{Field, ScrollId};

/// Everything a click, a key or a menu can ask for.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Minimize,
    Maximize,
    Close,

    FocusField(Field),
    Connect,
    SignIn,
    ChangeServer,
    SignOut,

    DismissNotice,
    CheckUpdates,
    OpenDownload,
    StartUpdate,
    CancelUpdate,
    InstallUpdate,
    ToggleUpdates,

    Open(Route),
    Back,
    Reload,
    ScrollRow(u32, f32),
    SelectSeason(usize),
    SelectVersion(usize),
    Sort(SortBy),
    ToggleUnplayed,
    ToggleFavorites,
    ToggleFavorite,
    TogglePlayed,

    /// Opens below, or beside, the given place.
    OpenMenu(Menu, Rect),

    Play {
        item: String,
        start: Option<f64>,
    },
    Player(PlayerAction),
    Group(GroupAction),

    Preset(&'static str),
    SetControl(&'static str, Value),
    ResetPicture,
    Explain(&'static str),

    SetLanguage(Option<Language>),
    ToggleAutoplay,
    SetAudioLanguage(Option<&'static str>),
    SetSubtitles(SubtitlePreference),
    SetQuality(Option<u64>),

    SetPreloadEpisodes(usize),
    SetPreloadSpace(u64),
    ClearPreloaded,
    LoadSeason,
    RemoveSeason,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlayerAction {
    TogglePlay,
    Skip(f64),
    Next,
    Previous,
    Restart,
    Retry,
    Leave,
    CancelCountdown,
    HideOffer,
    ToggleMute,
    Louder(f64),
    Audio(i64),
    Subtitles(Option<i64>),
    ToggleSubtitles,
    Speed(f64),
    Faster(i32),
    Quality(Option<u64>),
    Version(String),
    Fullscreen,
    /// Into a window of its own, or back.
    PopOut,
    TogglePanel,
    /// The group that watches together, or the list of groups.
    ToggleTogether,
    ToggleCompare,
    ToggleStats,
    ToggleHelp,
}

/// Watching together.
#[derive(Debug, Clone, PartialEq)]
pub enum GroupAction {
    Create,
    /// The id of the group.
    Join(String),
    Refresh,
    Leave,
    /// Without those who are still loading.
    Start,
    /// Plays the film of the group again.
    Follow,
}

/// What can be dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Slider {
    Seek,
    Volume,
    /// Key of a picture setting.
    Control(&'static str),
    /// Line between original and enhanced picture.
    Split,
    Scroll(ScrollId),
}
