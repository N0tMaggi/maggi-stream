//! Normalised view of a library, the same as in `packages/core/src/media.ts`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub name: String,
    pub avatar_tag: Option<String>,
    /// May search and download subtitles. Missing in sessions stored by older versions.
    #[serde(default)]
    pub can_manage_subtitles: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Movie,
    Series,
    Season,
    Episode,
    Collection,
    Folder,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageKind {
    Poster,
    Backdrop,
    Thumb,
    Logo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LibraryKind {
    Movies,
    Series,
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Library {
    pub id: String,
    pub name: String,
    pub kind: LibraryKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    pub item_id: String,
    pub tag: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Images {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<Image>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backdrop: Option<Image>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb: Option<Image>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<Image>,
}

impl Images {
    pub fn get(&self, kind: ImageKind) -> Option<&Image> {
        match kind {
            ImageKind::Poster => self.poster.as_ref(),
            ImageKind::Backdrop => self.backdrop.as_ref(),
            ImageKind::Thumb => self.thumb.as_ref(),
            ImageKind::Logo => self.logo.as_ref(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaItem {
    pub id: String,
    pub kind: ItemKind,
    pub title: String,
    pub overview: Option<String>,
    pub year: Option<i32>,
    pub runtime_seconds: Option<f64>,
    pub community_rating: Option<f64>,
    pub official_rating: Option<String>,
    pub genres: Vec<String>,
    pub series_id: Option<String>,
    pub series_title: Option<String>,
    pub season_id: Option<String>,
    pub season_number: Option<i32>,
    pub episode_number: Option<i32>,
    pub images: Images,
    pub played: bool,
    pub favorite: bool,
    pub position_seconds: f64,
    /// 0 to 1.
    pub progress: f64,
    pub unplayed_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: String,
    pub name: String,
    pub role: Option<String>,
    pub image_tag: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaItemDetails {
    #[serde(flatten)]
    pub item: MediaItem,
    pub tagline: Option<String>,
    pub studios: Vec<String>,
    pub people: Vec<Person>,
    pub versions: Vec<MediaVersion>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaVersion {
    pub id: String,
    pub name: String,
    pub container: Option<String>,
    pub size_bytes: Option<u64>,
    pub bitrate: Option<u64>,
    pub video: Option<VideoTrack>,
    pub audio: Vec<AudioTrack>,
    pub subtitles: Vec<SubtitleTrack>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum VideoRange {
    Sdr,
    Hdr,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoTrack {
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub bitrate: Option<u64>,
    pub frame_rate: Option<f64>,
    pub range: VideoRange,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioTrack {
    /// Jellyfin stream index.
    pub index: i64,
    pub label: String,
    pub language: Option<String>,
    pub codec: String,
    pub channels: Option<u32>,
    pub is_default: bool,
    /// Lives in a separate file next to the video.
    pub is_external: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleTrack {
    pub index: i64,
    pub label: String,
    pub language: Option<String>,
    pub codec: String,
    pub is_default: bool,
    pub is_forced: bool,
    /// Lives in a separate file next to the video.
    pub is_external: bool,
    pub is_text: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Name,
    Added,
    Released,
    Rating,
    Random,
}

#[derive(Debug, Clone, Default)]
pub struct ItemQuery {
    pub library_id: Option<String>,
    /// Empty means movies, series and collections.
    pub kinds: Vec<ItemKind>,
    pub search: Option<String>,
    pub genre: Option<String>,
    pub favorite: Option<bool>,
    pub unplayed: Option<bool>,
    pub sort: Option<SortBy>,
    pub descending: bool,
    pub offset: Option<u32>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: u32,
}
