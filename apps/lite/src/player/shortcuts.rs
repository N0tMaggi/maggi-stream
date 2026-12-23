//! Keyboard shortcuts of the player, the same as in `apps/web`.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_F11, VK_LEFT, VK_RIGHT, VK_SPACE, VK_UP,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Play,
    Back,
    Forward,
    BackLong,
    ForwardLong,
    Louder,
    Quieter,
    Mute,
    Fullscreen,
    Subtitles,
    Next,
    Slower,
    Faster,
    Picture,
    Compare,
    Stats,
    Help,
}

pub const COUNT: usize = 17;

/// In the order of `Text::shortcut_labels`, with the keys as they are shown.
pub const ALL: [(Shortcut, &str); COUNT] = [
    (Shortcut::Play, "K"),
    (Shortcut::Back, "←"),
    (Shortcut::Forward, "→"),
    (Shortcut::BackLong, "J"),
    (Shortcut::ForwardLong, "L"),
    (Shortcut::Louder, "↑"),
    (Shortcut::Quieter, "↓"),
    (Shortcut::Mute, "M"),
    (Shortcut::Fullscreen, "F"),
    (Shortcut::Subtitles, "C"),
    (Shortcut::Next, "N"),
    (Shortcut::Slower, "<"),
    (Shortcut::Faster, ">"),
    (Shortcut::Picture, "P"),
    (Shortcut::Compare, "V"),
    (Shortcut::Stats, "I"),
    (Shortcut::Help, "?"),
];

/// Characters instead of key codes, so that they work on every keyboard layout.
pub fn by_character(character: char) -> Option<Shortcut> {
    let typed = character.to_uppercase().to_string();
    ALL.iter()
        .find(|(_, key)| *key == typed)
        .map(|(shortcut, _)| *shortcut)
}

pub fn by_key(code: u16) -> Option<Shortcut> {
    [
        (VK_SPACE, Shortcut::Play),
        (VK_LEFT, Shortcut::Back),
        (VK_RIGHT, Shortcut::Forward),
        (VK_UP, Shortcut::Louder),
        (VK_DOWN, Shortcut::Quieter),
        (VK_F11, Shortcut::Fullscreen),
    ]
    .into_iter()
    .find(|(key, _)| key.0 == code)
    .map(|(_, shortcut)| shortcut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_work_in_both_cases() {
        assert_eq!(by_character('k'), Some(Shortcut::Play));
        assert_eq!(by_character('K'), Some(Shortcut::Play));
        assert_eq!(by_character('?'), Some(Shortcut::Help));
        assert_eq!(by_character(' '), None);
        assert_eq!(by_key(VK_SPACE.0), Some(Shortcut::Play));
    }
}
