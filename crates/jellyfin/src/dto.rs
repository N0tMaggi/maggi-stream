//! The parts of Jellyfin's answers that this client reads. Everything may be
//! missing or null.

use std::collections::HashMap;

use serde::{Deserialize, Deserializer};

/// Jellyfin sends `null` where a list or flag is empty.
fn or_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(
    deserializer: D,
) -> Result<T, D::Error> {
    Option::<T>::deserialize(deserializer).map(Option::unwrap_or_default)
}

macro_rules! dto {
    ($(#[$meta:meta])* $name:ident { $($(#[$field_meta:meta])* $field:ident: $type:ty),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Default, Deserialize)]
        #[serde(rename_all = "PascalCase", default)]
        pub struct $name {
            $($(#[$field_meta])* #[serde(deserialize_with = "or_default")] pub $field: $type,)*
        }
    };
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", bound = "T: Deserialize<'de>")]
pub struct QueryResultDto<T> {
    #[serde(default = "Vec::new", deserialize_with = "or_default")]
    pub items: Vec<T>,
    #[serde(default)]
    pub total_record_count: Option<u32>,
}

dto!(ServerInfoDto {
    server_name: String,
    version: String,
    product_name: String,
});
dto!(UserPolicyDto {
    enable_subtitle_management: bool,
});
dto!(UserDto {
    id: String,
    name: String,
    primary_image_tag: Option<String>,
    policy: UserPolicyDto,
});
dto!(AuthenticationDto {
    user: UserDto,
    access_token: String,
});
dto!(UserDataDto {
    playback_position_ticks: i64,
    played_percentage: f64,
    unplayed_item_count: u32,
    is_favorite: bool,
    played: bool,
});
dto!(PersonDto {
    id: String,
    name: String,
    role: Option<String>,
    primary_image_tag: Option<String>,
});
dto!(NameDto { name: String });
dto!(ItemDto {
    id: String,
    name: String,
    r#type: String,
    collection_type: Option<String>,
    overview: Option<String>,
    taglines: Vec<String>,
    genres: Vec<String>,
    studios: Vec<NameDto>,
    people: Vec<PersonDto>,
    production_year: Option<i32>,
    run_time_ticks: Option<i64>,
    community_rating: Option<f64>,
    official_rating: Option<String>,
    series_id: Option<String>,
    series_name: Option<String>,
    series_primary_image_tag: Option<String>,
    season_id: Option<String>,
    index_number: Option<i32>,
    parent_index_number: Option<i32>,
    image_tags: HashMap<String, String>,
    backdrop_image_tags: Vec<String>,
    parent_backdrop_item_id: Option<String>,
    parent_backdrop_image_tags: Vec<String>,
    parent_thumb_item_id: Option<String>,
    parent_thumb_image_tag: Option<String>,
    parent_logo_item_id: Option<String>,
    parent_logo_image_tag: Option<String>,
    user_data: UserDataDto,
    media_sources: Vec<MediaSourceDto>,
});
dto!(MediaStreamDto {
    index: i64,
    r#type: String,
    codec: Option<String>,
    language: Option<String>,
    display_title: Option<String>,
    title: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    bit_rate: Option<u64>,
    channels: Option<u32>,
    average_frame_rate: Option<f64>,
    real_frame_rate: Option<f64>,
    video_range: Option<String>,
    is_default: bool,
    is_forced: bool,
    is_external: bool,
    is_text_subtitle_stream: bool,
    delivery_method: Option<String>,
    delivery_url: Option<String>,
    is_external_url: bool,
});
dto!(MediaSourceDto {
    id: String,
    name: String,
    container: Option<String>,
    size: Option<u64>,
    bitrate: Option<u64>,
    #[serde(rename = "ETag")]
    etag: Option<String>,
    run_time_ticks: Option<i64>,
    media_streams: Vec<MediaStreamDto>,
    default_audio_stream_index: Option<i64>,
    default_subtitle_stream_index: Option<i64>,
    supports_direct_play: bool,
    transcoding_url: Option<String>,
});
dto!(PlaybackInfoDto {
    media_sources: Vec<MediaSourceDto>,
    play_session_id: String,
    error_code: Option<String>,
});
dto!(SyncPlayGroupDto {
    group_id: String,
    group_name: String,
    state: String,
    participants: Vec<String>,
});
dto!(UtcTimeDto {
    request_reception_time: String,
    response_transmission_time: String,
});
