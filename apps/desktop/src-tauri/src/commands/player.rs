use maggi_media_keys::NowPlaying;
use maggi_mpv::enhance::EnhanceSettings;
use maggi_mpv::{LoadRequest, Stats, SubtitleChoice};
use maggi_preload::Preloader;
use serde::Deserialize;
use serde_json::Value;
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};

use crate::error::{CommandError, Result};
use crate::media_protocol;
use crate::player::{Capabilities, PageEvent, PlayerHost, headers};
use crate::routes::{RouteKind, allowed};
use crate::session::SessionState;
use crate::surface::Insets;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    item_id: String,
    /// Set when the server would send the original file as it is.
    original: Option<Original>,
    url: String,
    start_seconds: f64,
    /// Place among the audio tracks inside the file, `null` for the default.
    audio: Option<usize>,
    subtitles: Subtitles,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Original {
    version_id: String,
    /// In the library of the server.
    size_bytes: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Subtitles {
    Off,
    /// Place among the subtitle tracks inside the file.
    Embedded {
        position: usize,
    },
    External {
        url: String,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Control {
    Play,
    Pause,
    Seek { seconds: f64 },
    Volume { volume: f64 },
    Muted { muted: bool },
    Rate { rate: f64 },
    SubtitleStyle { scale: f64, raised: f64 },
}

#[tauri::command(async)]
pub fn player_open(
    window: WebviewWindow,
    host: State<'_, PlayerHost>,
    events: Channel<PageEvent>,
) -> Result<u32> {
    host.open(&window, events)
}

#[tauri::command(async)]
pub fn player_close(
    window: WebviewWindow,
    host: State<'_, PlayerHost>,
    preloader: State<'_, Preloader>,
    id: u32,
) {
    if host.close(&window, Some(id)) {
        preloader.stopped();
    }
}

/// Accepts only media of the signed-in server. The token is added here. The original comes
/// from this computer if it has been loaded before.
#[tauri::command(async)]
pub fn player_load(
    host: State<'_, PlayerHost>,
    session: State<'_, SessionState>,
    preloader: State<'_, Preloader>,
    id: u32,
    source: Source,
) -> Result<()> {
    let client = session.signed_in()?;
    let resolve = |url: &str| {
        media_protocol::parse(url)
            .filter(|(path, _)| allowed("GET", path) == Some(RouteKind::Media))
            .map(|(path, query)| client.url(&path, &query))
            .ok_or_else(|| CommandError::new("forbidden", "This address cannot be played."))
    };
    let (player, group) = host.get_with_group(id)?;
    let url = resolve(&source.url)?;
    preloader.watching(&source.item_id);
    let file = source.original.and_then(|original| {
        preloader.play(&source.item_id, &original.version_id, original.size_bytes)
    });
    let request = LoadRequest {
        url: file.map_or(url, |file| file.to_string_lossy().into_owned()),
        headers: headers(&client),
        start_seconds: source.start_seconds,
        audio: source.audio,
        subtitles: match source.subtitles {
            Subtitles::Off => SubtitleChoice::Off,
            Subtitles::Embedded { position } => SubtitleChoice::Embedded(position),
            Subtitles::External { url } => SubtitleChoice::External(resolve(&url)?),
        },
    };
    Ok(
        group.load(&player, &source.item_id, source.start_seconds, || {
            player.load(request)
        })?,
    )
}

#[tauri::command(async)]
pub fn player_control(host: State<'_, PlayerHost>, id: u32, control: Control) -> Result<()> {
    let player = host.get(id)?;
    match control {
        Control::Play => player.play(),
        Control::Pause => player.pause(),
        Control::Seek { seconds } => player.seek(seconds),
        Control::Volume { volume } => player.set_volume(volume),
        Control::Muted { muted } => player.set_muted(muted),
        Control::Rate { rate } => player.set_rate(rate),
        Control::SubtitleStyle { scale, raised } => player.set_subtitle_style(scale, raised),
    }?;
    Ok(())
}

#[tauri::command]
pub fn player_enhance(host: State<'_, PlayerHost>, id: u32, settings: Value) -> Result<()> {
    host.get(id)?
        .set_enhance(EnhanceSettings::sanitize(&settings));
    Ok(())
}

#[tauri::command]
pub fn player_compare(host: State<'_, PlayerHost>, id: u32, split: Option<f64>) -> Result<()> {
    host.get(id)?.set_compare(split);
    Ok(())
}

#[tauri::command]
pub fn player_place(window: WebviewWindow, host: State<'_, PlayerHost>, id: u32, insets: Insets) {
    host.set_insets(&window, id, insets);
}

/// Puts the film into a window of its own, or back into the app.
#[tauri::command]
pub fn player_pop_out(window: WebviewWindow, host: State<'_, PlayerHost>, id: u32, open: bool) {
    host.set_pop_out(&window, id, open);
}

#[tauri::command]
pub fn player_capabilities(host: State<'_, PlayerHost>) -> Capabilities {
    host.capabilities()
}

/// What the media controls of the system show.
#[tauri::command(async)]
pub fn player_media(
    host: State<'_, PlayerHost>,
    id: u32,
    title: String,
    subtitle: String,
    next: bool,
) {
    host.show_media(
        id,
        &NowPlaying {
            title,
            subtitle,
            next,
        },
    );
}

#[tauri::command(async)]
pub fn player_stats(host: State<'_, PlayerHost>, id: u32) -> Result<Stats> {
    Ok(host.get(id)?.stats()?)
}
