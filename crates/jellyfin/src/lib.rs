//! Jellyfin client for the native apps.
//!
//! All calls block, so run them on a worker thread. A [`Client`] is cheap to
//! clone and shares its connections. Types mirror `packages/core/src/media.ts`.

mod address;
mod client;
mod dto;
mod error;
mod http;
mod map;
mod media;
mod playback;
mod session;
mod socket;
mod store;
mod sync_play;
pub mod time;

pub use address::{AddressError, ServerAddress};
pub use client::{Client, Device, Method, ServerInfo};
pub use error::{Error, Result};
pub use http::Download;
pub use media::{
    AudioTrack, Image, ImageKind, Images, ItemKind, ItemQuery, Library, LibraryKind, MediaItem,
    MediaItemDetails, MediaVersion, Page, Person, SortBy, SubtitleTrack, User, VideoRange,
    VideoTrack,
};
pub use playback::{
    PlayMethod, PlaybackProgress, PlaybackRequest, PlaybackSource, Protocol, SubtitleSelection,
};
pub use session::{Session, Token};
pub use socket::Socket;
pub use store::{Saved, SessionStore};
pub use sync_play::{SyncPlayCall, SyncPlayGroup, SyncPlayMoment, group_name};
