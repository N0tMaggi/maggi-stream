use crate::{MediaKey, NowPlaying, Playback};

pub struct MediaKeys(());

impl MediaKeys {
    pub fn new(_window: isize, _on_key: impl Fn(MediaKey) + Send + 'static) -> Option<Self> {
        None
    }

    pub fn show(&self, _playing: &NowPlaying) {}

    pub fn set_playback(&self, _playback: Playback) {}
}
