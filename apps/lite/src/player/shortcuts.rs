//! Keyboard shortcuts of the player, the same as in `apps/web`.

use crate::ui::KeyCode;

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
    PopOut,
    Subtitles,
    Next,
    Slower,
    Faster,
    Together,
    Picture,
    Compare,
    Stats,
    Help,
}

pub const COUNT: usize = 19;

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
    (Shortcut::PopOut, "O"),
    (Shortcut::Subtitles, "C"),
    (Shortcut::Next, "N"),
    (Shortcut::Slower, "<"),
    (Shortcut::Faster, ">"),
    (Shortcut::Together, "G"),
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

pub fn by_key(code: KeyCode) -> Option<Shortcut> {
    [
        (KeyCode::Space, Shortcut::Play),
        (KeyCode::Left, Shortcut::Back),
        (KeyCode::Right, Shortcut::Forward),
        (KeyCode::Up, Shortcut::Louder),
        (KeyCode::Down, Shortcut::Quieter),
        (KeyCode::F11, Shortcut::Fullscreen),
    ]
    .into_iter()
    .find(|(key, _)| *key == code)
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
        assert_eq!(by_key(KeyCode::Space), Some(Shortcut::Play));
    }
}
