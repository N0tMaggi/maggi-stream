//! The fonts: Inter is part of the app, everything Inter cannot write comes
//! from the system. Only fonts that are really needed are opened.

use std::collections::HashSet;
use std::ffi::CStr;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Arc;

use cosmic_text::FontSystem;
use cosmic_text::fontdb::{Database, Source};
use fontconfig_sys::constants::{FC_CHARSET, FC_FAMILY, FC_FILE, FC_INDEX};
use fontconfig_sys::{
    FcCharSetAddChar, FcCharSetCreate, FcCharSetDestroy, FcCharSetHasChar, FcConfigDestroy,
    FcConfigSubstitute, FcDefaultSubstitute, FcFontMatch, FcInitLoadConfigAndFonts, FcMatchPattern,
    FcPatternAddCharSet, FcPatternAddString, FcPatternCreate, FcPatternDestroy,
    FcPatternGetCharSet, FcPatternGetInteger, FcPatternGetString, FcResultMatch,
};

const INTER: [&[u8]; 2] = [
    include_bytes!("../../../assets/inter/latin.ttf"),
    include_bytes!("../../../assets/inter/latin-ext.ttf"),
];

pub fn system() -> FontSystem {
    let mut fonts = Database::new();
    for data in INTER {
        fonts.load_font_source(Source::Binary(Arc::new(data)));
    }
    FontSystem::new_with_locale_and_db("en-US".into(), fonts)
}

/// Which characters have been looked up in the system.
#[derive(Default)]
pub struct Fallback {
    known: HashSet<char>,
    loaded: HashSet<(PathBuf, u32)>,
}

impl Fallback {
    /// Opens fonts of the system for characters without a glyph. Returns true
    /// when there is a new one.
    pub fn load(&mut self, fonts: &mut FontSystem, missing: &[char]) -> bool {
        let new: Vec<char> = missing
            .iter()
            .copied()
            .filter(|character| self.known.insert(*character))
            .collect();
        if new.is_empty() {
            return false;
        }
        let mut found = false;
        for font in find(&new) {
            if self.loaded.insert(font.clone()) {
                open(fonts.db_mut(), &font.0, font.1);
                found = true;
            }
        }
        found
    }
}

/// Adds one face of a file that may be a whole collection.
fn open(fonts: &mut Database, path: &Path, index: u32) {
    let mut file = Database::new();
    if file.load_font_file(path).is_err() {
        return;
    }
    if let Some(face) = file.faces().find(|face| face.index == index) {
        fonts.push_face_info(face.clone());
    }
}

/// Asks fontconfig for the best font of each character.
fn find(characters: &[char]) -> Vec<(PathBuf, u32)> {
    // SAFETY: everything created here is released again. The strings that
    // fontconfig returns are copied before their pattern goes.
    unsafe {
        let config = FcInitLoadConfigAndFonts();
        if config.is_null() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for character in characters {
            let code = u32::from(*character);
            let pattern = FcPatternCreate();
            let set = FcCharSetCreate();
            FcCharSetAddChar(set, code);
            FcPatternAddCharSet(pattern, FC_CHARSET.as_ptr(), set);
            FcPatternAddString(pattern, FC_FAMILY.as_ptr(), c"sans-serif".as_ptr().cast());
            FcConfigSubstitute(config, pattern, FcMatchPattern);
            FcDefaultSubstitute(pattern);
            let mut result = FcResultMatch;
            let font = FcFontMatch(config, pattern, &mut result);
            if !font.is_null() {
                let mut covered = ptr::null_mut();
                let mut file = ptr::null_mut();
                let mut index = 0;
                if FcPatternGetCharSet(font, FC_CHARSET.as_ptr(), 0, &mut covered) == FcResultMatch
                    && FcCharSetHasChar(covered, code) != 0
                    && FcPatternGetString(font, FC_FILE.as_ptr(), 0, &mut file) == FcResultMatch
                {
                    FcPatternGetInteger(font, FC_INDEX.as_ptr(), 0, &mut index);
                    let path = CStr::from_ptr(file.cast()).to_string_lossy().into_owned();
                    // The upper half names an instance of a variable font.
                    found.push((path.into(), index as u32 & 0xffff));
                }
                FcPatternDestroy(font);
            }
            FcCharSetDestroy(set);
            FcPatternDestroy(pattern);
        }
        FcConfigDestroy(config);
        found
    }
}
