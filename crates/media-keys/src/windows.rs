use std::sync::{Mutex, PoisonError};

use windows::Foundation::TypedEventHandler;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton as Button,
    SystemMediaTransportControlsButtonPressedEventArgs as Pressed,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::core::{HSTRING, Ref, Result, factory};

use crate::{MediaKey, NowPlaying, Playback};

/// Belongs to one top-level window, which can have only one of these at a time.
pub struct MediaKeys {
    controls: SystemMediaTransportControls,
    handler: i64,
    playback: Mutex<Option<Playback>>,
}

impl MediaKeys {
    /// `on_key` runs on a thread of Windows. `None` when Windows has no media controls, as in
    /// its N editions.
    pub fn new(window: isize, on_key: impl Fn(MediaKey) + Send + 'static) -> Option<Self> {
        Self::register(window, on_key).ok()
    }

    fn register(window: isize, on_key: impl Fn(MediaKey) + Send + 'static) -> Result<Self> {
        let interop =
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
        // SAFETY: A handle without a window only makes the call fail.
        let controls: SystemMediaTransportControls =
            unsafe { interop.GetForWindow(HWND(window as *mut _)) }?;
        let handler = controls.ButtonPressed(&TypedEventHandler::new(
            move |_: Ref<SystemMediaTransportControls>, pressed: Ref<Pressed>| {
                if let Some(key) = key(pressed.ok()?.Button()?) {
                    on_key(key);
                }
                Ok(())
            },
        ))?;
        // From here on dropping it takes everything back.
        let keys = Self {
            controls,
            handler,
            playback: Mutex::new(None),
        };
        keys.controls.SetIsPlayEnabled(true)?;
        keys.controls.SetIsPauseEnabled(true)?;
        keys.controls.SetIsStopEnabled(true)?;
        keys.controls.SetIsPreviousEnabled(true)?;
        keys.controls.SetIsEnabled(true)?;
        Ok(keys)
    }

    pub fn show(&self, playing: &NowPlaying) {
        // Without it the keys still work.
        let _ = self.try_show(playing);
    }

    fn try_show(&self, playing: &NowPlaying) -> Result<()> {
        self.controls.SetIsNextEnabled(playing.next)?;
        let display = self.controls.DisplayUpdater()?;
        display.SetType(MediaPlaybackType::Video)?;
        let video = display.VideoProperties()?;
        video.SetTitle(&HSTRING::from(&playing.title))?;
        video.SetSubtitle(&HSTRING::from(&playing.subtitle))?;
        display.Update()
    }

    /// Decides whether the key for both plays or pauses. May be called for every new position.
    pub fn set_playback(&self, playback: Playback) {
        let mut current = self.playback.lock().unwrap_or_else(PoisonError::into_inner);
        if current.replace(playback) != Some(playback) {
            let _ = self.controls.SetPlaybackStatus(match playback {
                Playback::Playing => MediaPlaybackStatus::Playing,
                Playback::Paused => MediaPlaybackStatus::Paused,
                Playback::Changing => MediaPlaybackStatus::Changing,
            });
        }
    }
}

impl Drop for MediaKeys {
    fn drop(&mut self) {
        let _ = self.controls.RemoveButtonPressed(self.handler);
        let _ = self.controls.DisplayUpdater().and_then(|d| d.ClearAll());
        let _ = self.controls.SetIsEnabled(false);
    }
}

fn key(button: Button) -> Option<MediaKey> {
    match button {
        Button::Play => Some(MediaKey::Play),
        // Leaving the film would be a surprise.
        Button::Pause | Button::Stop => Some(MediaKey::Pause),
        Button::Next => Some(MediaKey::Next),
        Button::Previous => Some(MediaKey::Previous),
        _ => None,
    }
}
