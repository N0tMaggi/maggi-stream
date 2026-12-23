//! Shape of the texts for the picture settings. The wording is the one of
//! `packages/core`, a test compares both.

use maggi_mpv::enhance::{ControlKind, controls, groups};

use super::{de, en};

pub struct GroupText {
    pub id: &'static str,
    pub label: &'static str,
    pub help: &'static str,
}

pub struct OptionText {
    pub value: &'static str,
    pub label: &'static str,
    pub help: &'static str,
}

pub struct ControlText {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub help: &'static str,
    pub options: &'static [OptionText],
}

pub struct PresetText {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

/// Groups and controls are in the order of `maggi_mpv::enhance`.
pub struct PictureText {
    pub groups: [GroupText; groups().len()],
    pub controls: [ControlText; controls().len()],
    pub presets: [PresetText; 8],
}

impl PictureText {
    pub fn control(&self, key: &str) -> Option<&ControlText> {
        self.controls.iter().find(|control| control.key == key)
    }
}

impl ControlText {
    pub fn option(&self, value: &str) -> Option<&OptionText> {
        self.options.iter().find(|option| option.value == value)
    }
}

// A missing or misplaced text stops the build, in either language.
const _: () = assert!(fits_the_controls(&en::PICTURE) && fits_the_controls(&de::PICTURE));

const fn fits_the_controls(text: &PictureText) -> bool {
    let mut i = 0;
    while i < groups().len() {
        if !same(text.groups[i].id, groups()[i].0) {
            return false;
        }
        i += 1;
    }
    i = 0;
    while i < controls().len() {
        if !same(text.controls[i].key, controls()[i].key) {
            return false;
        }
        let options: &[(&str, &str)] = match controls()[i].kind {
            ControlKind::Select { options } => options,
            _ => &[],
        };
        if text.controls[i].options.len() != options.len() {
            return false;
        }
        let mut k = 0;
        while k < options.len() {
            if !same(text.controls[i].options[k].value, options[k].0) {
                return false;
            }
            k += 1;
        }
        i += 1;
    }
    true
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}
