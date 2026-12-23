use crate::dto::{ItemDto, MediaSourceDto, MediaStreamDto, UserDto};
use crate::media::{
    AudioTrack, Image, Images, ItemKind, Library, LibraryKind, MediaItem, MediaItemDetails,
    MediaVersion, Person, SubtitleTrack, User, VideoRange, VideoTrack,
};

/// Jellyfin measures time in ticks of 100 ns.
const TICKS_PER_SECOND: f64 = 10_000_000.0;

pub fn ticks_to_seconds(ticks: i64) -> f64 {
    ticks as f64 / TICKS_PER_SECOND
}

pub fn seconds_to_ticks(seconds: f64) -> i64 {
    (seconds.max(0.0) * TICKS_PER_SECOND).round() as i64
}

const TYPES: [(&str, ItemKind); 9] = [
    ("Movie", ItemKind::Movie),
    ("Series", ItemKind::Series),
    ("Season", ItemKind::Season),
    ("Episode", ItemKind::Episode),
    ("BoxSet", ItemKind::Collection),
    ("Folder", ItemKind::Folder),
    ("Video", ItemKind::Other),
    ("CollectionFolder", ItemKind::Folder),
    ("UserView", ItemKind::Folder),
];

pub fn item_type(kind: ItemKind) -> &'static str {
    TYPES
        .iter()
        .find(|(_, k)| *k == kind)
        .map_or("Video", |(name, _)| name)
}

fn item_kind(name: &str) -> ItemKind {
    TYPES
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(ItemKind::Other, |(_, kind)| *kind)
}

fn text(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.is_empty())
}

pub fn user(dto: UserDto) -> User {
    User {
        id: dto.id,
        name: dto.name,
        avatar_tag: dto.primary_image_tag,
        can_manage_subtitles: dto.policy.enable_subtitle_management,
    }
}

/// `None` for libraries without video, such as music or books.
pub fn library(dto: ItemDto) -> Option<Library> {
    let kind = match dto.collection_type.as_deref() {
        Some("movies") => LibraryKind::Movies,
        Some("tvshows") => LibraryKind::Series,
        None | Some("" | "boxsets" | "homevideos" | "folders" | "unknown") => LibraryKind::Mixed,
        Some(_) => return None,
    };
    Some(Library {
        id: dto.id,
        name: dto.name,
        kind,
    })
}

fn image(item: Option<&String>, tag: Option<&String>) -> Option<Image> {
    Some(Image {
        item_id: item?.clone(),
        tag: tag?.clone(),
    })
}

fn images(dto: &ItemDto) -> Images {
    let own = |kind: &str| image(Some(&dto.id), dto.image_tags.get(kind));
    let primary = own("Primary");
    let series_poster = image(
        dto.series_id.as_ref(),
        dto.series_primary_image_tag.as_ref(),
    );
    let parent_thumb = image(
        dto.parent_thumb_item_id.as_ref(),
        dto.parent_thumb_image_tag.as_ref(),
    );
    // The primary image of an episode is a wide still, so it serves as the thumb.
    let (poster, thumb) = if dto.r#type == "Episode" {
        (series_poster, primary.or(parent_thumb))
    } else {
        (primary.or(series_poster), own("Thumb").or(parent_thumb))
    };
    Images {
        poster,
        thumb,
        backdrop: image(Some(&dto.id), dto.backdrop_image_tags.first()).or_else(|| {
            image(
                dto.parent_backdrop_item_id.as_ref(),
                dto.parent_backdrop_image_tags.first(),
            )
        }),
        logo: own("Logo").or_else(|| {
            image(
                dto.parent_logo_item_id.as_ref(),
                dto.parent_logo_image_tag.as_ref(),
            )
        }),
    }
}

pub fn media_item(dto: ItemDto) -> MediaItem {
    let kind = item_kind(&dto.r#type);
    let runtime = dto.run_time_ticks.filter(|t| *t > 0).map(ticks_to_seconds);
    let position = ticks_to_seconds(dto.user_data.playback_position_ticks);
    let progress = runtime
        .map_or(dto.user_data.played_percentage / 100.0, |runtime| {
            position / runtime
        })
        .clamp(0.0, 1.0);
    let images = images(&dto);
    let is_season = kind == ItemKind::Season;
    MediaItem {
        season_id: if is_season {
            Some(dto.id.clone())
        } else {
            dto.season_id
        },
        season_number: if is_season {
            dto.index_number
        } else {
            dto.parent_index_number
        },
        episode_number: dto.index_number.filter(|_| kind == ItemKind::Episode),
        id: dto.id,
        kind,
        title: dto.name,
        overview: text(dto.overview),
        year: dto.production_year,
        runtime_seconds: runtime,
        community_rating: dto.community_rating,
        official_rating: text(dto.official_rating),
        genres: dto.genres,
        series_id: dto.series_id,
        series_title: dto.series_name,
        images,
        played: dto.user_data.played,
        favorite: dto.user_data.is_favorite,
        position_seconds: position,
        progress,
        unplayed_count: dto.user_data.unplayed_item_count,
    }
}

pub fn media_item_details(mut dto: ItemDto) -> MediaItemDetails {
    let people = std::mem::take(&mut dto.people);
    let studios = std::mem::take(&mut dto.studios);
    let versions = std::mem::take(&mut dto.media_sources);
    let tagline = text(dto.taglines.first().cloned());
    MediaItemDetails {
        item: media_item(dto),
        tagline,
        studios: studios
            .into_iter()
            .map(|s| s.name)
            .filter(|n| !n.is_empty())
            .collect(),
        people: people
            .into_iter()
            .filter(|p| !p.id.is_empty() && !p.name.is_empty())
            .map(|p| Person {
                id: p.id,
                name: p.name,
                role: text(p.role),
                image_tag: p.primary_image_tag,
            })
            .collect(),
        versions: versions.into_iter().map(media_version).collect(),
    }
}

fn label(stream: &MediaStreamDto) -> String {
    [&stream.display_title, &stream.title, &stream.language]
        .into_iter()
        .flatten()
        .find(|t| !t.is_empty())
        .cloned()
        .unwrap_or_else(|| format!("Track {}", stream.index))
}

fn codec(stream: &MediaStreamDto) -> String {
    stream.codec.clone().unwrap_or_else(|| "unknown".into())
}

pub fn media_version(source: MediaSourceDto) -> MediaVersion {
    let of_type = |kind: &'static str| {
        source
            .media_streams
            .iter()
            .filter(move |s| s.r#type == kind)
    };
    MediaVersion {
        video: of_type("Video").next().map(|s| VideoTrack {
            codec: codec(s),
            width: s.width.unwrap_or(0),
            height: s.height.unwrap_or(0),
            bitrate: s.bit_rate,
            frame_rate: s.real_frame_rate.or(s.average_frame_rate),
            range: match s.video_range.as_deref() {
                Some("HDR") => VideoRange::Hdr,
                _ => VideoRange::Sdr,
            },
        }),
        audio: of_type("Audio")
            .map(|s| AudioTrack {
                index: s.index,
                label: label(s),
                language: s.language.clone(),
                codec: codec(s),
                channels: s.channels,
                is_default: s.is_default,
                is_external: s.is_external,
            })
            .collect(),
        subtitles: of_type("Subtitle")
            .map(|s| SubtitleTrack {
                index: s.index,
                label: label(s),
                language: s.language.clone(),
                codec: codec(s),
                is_default: s.is_default,
                is_forced: s.is_forced,
                is_external: s.is_external,
                is_text: s.is_text_subtitle_stream,
            })
            .collect(),
        id: source.id,
        name: source.name,
        container: source.container,
        size_bytes: source.size,
        bitrate: source.bitrate,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn maps_an_episode_with_nulls() {
        let dto: ItemDto = serde_json::from_value(json!({
            "Id": "e1", "Name": "Pilot", "Type": "Episode", "Overview": null, "Genres": null,
            "RunTimeTicks": 1_000_000_000, "SeriesId": "s1", "SeriesName": "Show",
            "SeriesPrimaryImageTag": "sp", "SeasonId": "s1-1", "IndexNumber": 3,
            "ParentIndexNumber": 1, "ImageTags": { "Primary": "still" }, "BackdropImageTags": [],
            "ParentBackdropItemId": "s1", "ParentBackdropImageTags": ["bd"],
            "UserData": { "PlaybackPositionTicks": 250_000_000, "PlayedPercentage": null }
        }))
        .unwrap();
        let item = media_item(dto);
        assert_eq!(item.kind, ItemKind::Episode);
        assert_eq!(
            (item.season_number, item.episode_number),
            (Some(1), Some(3))
        );
        assert_eq!((item.position_seconds, item.progress), (25.0, 0.25));
        assert_eq!(item.images.poster.unwrap().item_id, "s1");
        assert_eq!(item.images.thumb.unwrap().tag, "still");
        assert_eq!(item.images.backdrop.unwrap().tag, "bd");
        assert_eq!(item.overview, None);
    }

    #[test]
    fn hides_libraries_without_video() {
        let view = |kind: &str| {
            library(ItemDto {
                collection_type: Some(kind.into()),
                ..Default::default()
            })
        };
        assert_eq!(view("tvshows").unwrap().kind, LibraryKind::Series);
        assert!(view("music").is_none());
    }
}
