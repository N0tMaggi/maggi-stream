use maggi_media_keys::NowPlaying;
use maggi_mpv::enhance::EnhanceSettings;
use maggi_mpv::{LoadRequest, Stats, SubtitleChoice};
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
    url: String,
    start_seconds: f64,
    /// Place among the audio tracks inside the file, `null` for the default.
    audio: Option<usize>,
    subtitles: Subtitles,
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
pub fn player_close(window: WebviewWindow, host: State<'_, PlayerHost>, id: u32) {
    host.close(&window, Some(id));
}

/// Accepts only media of the signed-in server. The token is added here.
#[tauri::command(async)]
pub fn player_load(
    host: State<'_, PlayerHost>,
    session: State<'_, SessionState>,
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
    let request = LoadRequest {
        url: resolve(&source.url)?,
        headers: headers(&client),
        start_seconds: source.start_seconds,
        audio: source.audio,
        subtitles: match source.subtitles {
            Subtitles::Off => SubtitleChoice::Off,
            Subtitles::Embedded { position } => SubtitleChoice::Embedded(position),
            Subtitles::External { url } => SubtitleChoice::External(resolve(&url)?),
        },
    };
    Ok(host.get(id)?.load(request)?)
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
