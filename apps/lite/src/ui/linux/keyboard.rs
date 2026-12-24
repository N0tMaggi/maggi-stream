//! From keys to characters, with the layout of the user and dead keys.

use std::ffi::OsString;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, KeyButMask};
use x11rb::rust_connection::RustConnection;
use xkbcommon::xkb::{self, compose};
use xkeysym::Keysym;

use crate::Result;
use crate::ui::KeyCode;

pub struct Keyboard {
    first: u8,
    per_key: usize,
    symbols: Vec<u32>,
    /// `None` until the first key, and when the system has no rules.
    compose: Option<compose::State>,
    ready: bool,
}

/// A key that has been pressed.
pub struct Pressed {
    pub symbol: Keysym,
    /// Same key without Shift in the first layout, for shortcuts.
    pub plain: Keysym,
    pub text: String,
}

impl Keyboard {
    pub fn load(connection: &RustConnection) -> Result<Self> {
        let setup = connection.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let mapping = connection.get_keyboard_mapping(first, last - first + 1)?;
        let mapping = mapping.reply()?;
        Ok(Self {
            first,
            per_key: usize::from(mapping.keysyms_per_keycode),
            symbols: mapping.keysyms,
            compose: None,
            ready: false,
        })
    }

    /// The layout may be a different one now.
    pub fn reload(&mut self, connection: &RustConnection) {
        if let Ok(new) = Self::load(connection) {
            (self.per_key, self.symbols) = (new.per_key, new.symbols);
        }
    }

    pub fn press(&mut self, code: u8, state: KeyButMask) -> Pressed {
        let symbol = self.symbol(code, state);
        let plain = self.at(code, 0);
        let mut pressed = Pressed {
            symbol,
            plain,
            text: String::new(),
        };
        if symbol.is_modifier_key() {
            return pressed;
        }
        let shortcut = KeyButMask::CONTROL | KeyButMask::MOD1;
        if !state.intersects(shortcut) {
            pressed.text = self.compose(symbol);
        }
        pressed
    }

    fn compose(&mut self, symbol: Keysym) -> String {
        if !std::mem::replace(&mut self.ready, true) {
            self.compose = compose_rules();
        }
        let plain = || symbol.key_char().map(String::from).unwrap_or_default();
        let Some(state) = &mut self.compose else {
            return plain();
        };
        state.feed(symbol);
        match state.status() {
            compose::Status::Nothing => plain(),
            compose::Status::Composing => String::new(),
            compose::Status::Composed => {
                let text = state.utf8().unwrap_or_default();
                state.reset();
                text
            }
            compose::Status::Cancelled => {
                state.reset();
                String::new()
            }
        }
    }

    /// The server lists two layouts with two levels each, then the levels with
    /// AltGr of both.
    fn symbol(&self, code: u8, state: KeyButMask) -> Keysym {
        let bits = u16::from(state);
        let layout = usize::from(bits >> 13 & 1) * 2;
        let shift = state.contains(KeyButMask::SHIFT);
        let third = if state.contains(KeyButMask::MOD5) {
            4
        } else {
            0
        };
        let pick = |level: usize| {
            [third + layout + level, layout + level, layout, level, 0]
                .into_iter()
                .map(|index| self.at(code, index))
                .find(|symbol| symbol.raw() != 0)
                .unwrap_or_default()
        };
        if state.contains(KeyButMask::MOD2) {
            let number = pick(1);
            if number.is_keypad_key() {
                return pick(usize::from(!shift));
            }
        }
        let symbol = pick(usize::from(shift));
        if state.contains(KeyButMask::LOCK) && symbol.key_char().is_some_and(char::is_alphabetic) {
            return pick(usize::from(!shift));
        }
        symbol
    }

    fn at(&self, code: u8, index: usize) -> Keysym {
        let key = usize::from(code.saturating_sub(self.first));
        let symbol = (index < self.per_key)
            .then(|| self.symbols.get(key * self.per_key + index))
            .flatten();
        Keysym::new(symbol.copied().unwrap_or_default())
    }
}

/// The rules for dead keys of the language of the user.
fn compose_rules() -> Option<compose::State> {
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"]
        .into_iter()
        .filter_map(std::env::var_os)
        .find(|value| !value.is_empty())
        .unwrap_or_else(|| OsString::from("C"));
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let table = compose::Table::new_from_locale(&context, &locale, compose::COMPILE_NO_FLAGS);
    Some(compose::State::new(&table.ok()?, compose::STATE_NO_FLAGS))
}

pub fn key_code(pressed: &Pressed) -> KeyCode {
    use Keysym as K;
    match pressed.symbol {
        K::BackSpace => KeyCode::Back,
        K::Down | K::KP_Down => KeyCode::Down,
        K::End | K::KP_End => KeyCode::End,
        K::Escape => KeyCode::Escape,
        K::F4 => KeyCode::F4,
        K::F5 => KeyCode::F5,
        K::F11 => KeyCode::F11,
        K::Home | K::KP_Home => KeyCode::Home,
        K::Left | K::KP_Left => KeyCode::Left,
        K::Page_Down | K::KP_Page_Down => KeyCode::PageDown,
        K::Page_Up | K::KP_Page_Up => KeyCode::PageUp,
        K::Return | K::KP_Enter => KeyCode::Return,
        K::Right | K::KP_Right => KeyCode::Right,
        K::space => KeyCode::Space,
        K::Tab | K::ISO_Left_Tab => KeyCode::Tab,
        K::Up | K::KP_Up => KeyCode::Up,
        symbol if [symbol, pressed.plain].contains(&K::f) => KeyCode::F,
        _ => KeyCode::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Q with @ as on a German keyboard, then a key of the number pad.
    fn keyboard() -> Keyboard {
        let q = [0x71, 0x51, 0x6ca, 0x6ea, 0x40, 0, 0, 0];
        let seven = [0xff95, 0xffb7, 0xff95, 0xffb7, 0, 0, 0, 0];
        Keyboard {
            first: 8,
            per_key: 8,
            symbols: [q, seven].concat(),
            compose: None,
            ready: true,
        }
    }

    fn character(code: u8, state: KeyButMask) -> Option<char> {
        keyboard().symbol(code, state).key_char()
    }

    #[test]
    fn modifiers_choose_the_character() {
        let none = KeyButMask::default();
        assert_eq!(character(8, none), Some('q'));
        assert_eq!(character(8, KeyButMask::SHIFT), Some('Q'));
        assert_eq!(character(8, KeyButMask::LOCK), Some('Q'));
        assert_eq!(character(8, KeyButMask::MOD5), Some('@'));
        assert_eq!(character(8, KeyButMask::from(1_u16 << 13)), Some('й'));
    }

    #[test]
    fn num_lock_makes_numbers() {
        let mut keyboard = keyboard();
        let pressed = keyboard.press(9, KeyButMask::default());
        assert_eq!(key_code(&pressed), KeyCode::Home);
        assert_eq!(keyboard.press(9, KeyButMask::MOD2).text, "7");
    }
}
