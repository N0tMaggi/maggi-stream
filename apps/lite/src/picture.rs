//! Rules around the picture settings: which ones work right now, how values are
//! written and which steps a menu offers.

use maggi_mpv::enhance::{
    Control, ControlKind, Engine, EnhanceSettings, Fit, PictureSize, built_in_presets, controls,
};
use serde_json::{Value, json};

use crate::format;
use crate::settings::Picture;
use crate::text::Text;

/// What the graphics card and the display can do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub rtx: bool,
    pub hdr: bool,
}

pub fn control(key: &str) -> Option<&'static Control> {
    controls().iter().find(|control| control.key == key)
}

/// All values by key.
pub fn values(settings: &EnhanceSettings) -> Value {
    serde_json::to_value(settings).unwrap_or_default()
}

impl Picture {
    pub fn set(&mut self, key: &str, value: Value) {
        let mut all = values(&self.values);
        all[key] = value;
        self.values = EnhanceSettings::sanitize(&all);
    }

    pub fn apply_preset(&mut self, id: &str) {
        if let Some(preset) = built_in_presets().into_iter().find(|p| p.id == id) {
            self.preset = Some(preset.id.into());
            self.values = preset.settings.with_framing_of(&self.values);
        }
    }

    /// Whether the values are no longer those of the preset. The framing belongs
    /// to the film and does not count.
    pub fn is_changed(&self) -> bool {
        !built_in_presets().into_iter().any(|p| {
            Some(p.id) == self.preset.as_deref()
                && p.settings.with_framing_of(&self.values) == self.values
        })
    }

    /// Name of the preset, with a note if it has been changed.
    pub fn name(&self, text: &Text) -> String {
        let preset = text
            .picture
            .presets
            .iter()
            .find(|p| Some(p.id) == self.preset.as_deref());
        match preset {
            Some(preset) if self.is_changed() => format!("{}, {}", preset.name, text.changed),
            Some(preset) => preset.name.to_owned(),
            None => text.changed.to_owned(),
        }
    }
}

/// Size of the whole picture in a window. Larger than the window where it is cut
/// off. The same rule as in `maggi_mpv`, which keeps it to itself.
pub fn size(settings: &EnhanceSettings, file_aspect: f32, (w, h): (f32, f32)) -> (f32, f32) {
    let aspect = settings.aspect.ratio().map_or(file_aspect, |a| a as f32);
    let zoom = settings.zoom as f32;
    let (width, height) = match settings.fit {
        Fit::Fit => (w.min(h * aspect), h.min(w / aspect)),
        Fit::Fill => (w.max(h * aspect), h.max(w / aspect)),
        Fit::Stretch => (w, h),
    };
    (width * zoom, height * zoom)
}

/// Why a setting has no effect right now.
pub fn problem(
    key: &str,
    settings: &EnhanceSettings,
    can: Capabilities,
    text: &Text,
) -> Option<&'static str> {
    match key {
        "engine" | "fit" | "zoom" => None,
        "aspect" => (settings.fit == Fit::Stretch).then_some(text.stretched),
        "rtxSuperResolution" => (!can.rtx).then_some(text.no_rtx),
        "rtxHdr" => (!can.rtx || !can.hdr).then_some(text.no_hdr),
        "targetResolution" if can.rtx => (settings.engine == Engine::Native
            && !settings.rtx_super_resolution)
            .then_some(text.needs_custom_or_rtx),
        _ if settings.engine == Engine::Native => Some(text.needs_custom),
        "sharpenRadius" => (settings.sharpen == 0.0).then_some(text.needs_sharpen),
        "grainSize" | "grainColor" | "grainShadows" => {
            (settings.grain == 0.0).then_some(text.needs_grain)
        }
        _ => None,
    }
}

/// `720p → 1440p`, or that nothing is upscaled, and the same as a sentence.
pub fn size_texts(size: &PictureSize, text: &Text) -> (String, String) {
    let film = format::resolution(size.source);
    match size.calculated {
        Some(calculated) if (size.scale - 1.0).abs() >= 0.01 => {
            let target = format::resolution(calculated);
            (
                format!("{film} → {target}"),
                (text.calculated_size_help)(&film, &target),
            )
        }
        _ => (
            (text.original_size)(&film),
            (text.original_size_help)(&film),
        ),
    }
}

/// The reason that all settings of a group share, to say it only once.
pub fn group_problem(
    group: &str,
    settings: &EnhanceSettings,
    can: Capabilities,
    text: &Text,
) -> Option<&'static str> {
    let mut problems = controls()
        .iter()
        .filter(|control| control.group == group)
        .map(|control| problem(control.key, settings, can, text));
    let first = problems.next()??;
    problems
        .all(|problem| problem == Some(first))
        .then_some(first)
}

pub fn display(control: &Control, value: &Value, text: &Text) -> String {
    match control.kind {
        ControlKind::Range { step, unit, .. } => {
            let value = value.as_f64().unwrap_or_default();
            let number = format::number(value, decimals(step), text.decimal_separator);
            format!("{number} {unit}").trim_end().to_owned()
        }
        ControlKind::Toggle => {
            let on = value.as_bool().unwrap_or_default();
            if on { text.on } else { text.off }.to_owned()
        }
        ControlKind::Select { .. } => {
            let value = value.as_str().unwrap_or_default();
            text.picture
                .control(control.key)
                .and_then(|control| control.option(value))
                .map_or(value, |option| option.label)
                .to_owned()
        }
    }
}

/// What a menu offers for a setting. Ranges get five steps and the current value.
pub fn choices(control: &Control, current: &Value) -> Vec<Value> {
    match control.kind {
        ControlKind::Toggle => vec![json!(false), json!(true)],
        ControlKind::Select { options } => options.iter().map(|(id, _)| json!(id)).collect(),
        ControlKind::Range { min, max, step, .. } => {
            let mut stops: Vec<f64> = (0..5)
                .map(|i| snap(min, max, step, f64::from(i) / 4.0))
                .chain(current.as_f64())
                .collect();
            stops.sort_by(f64::total_cmp);
            stops.dedup();
            stops.into_iter().map(Value::from).collect()
        }
    }
}

/// The value at `fraction` of a range, on the nearest step.
pub fn snap(min: f64, max: f64, step: f64, fraction: f64) -> f64 {
    let steps = ((max - min) * fraction / step).round();
    let value = (min + steps * step).clamp(min, max);
    // Removes the dust of binary fractions.
    let precision = 10_f64.powi(decimals(step) as i32);
    (value * precision).round() / precision
}

fn decimals(step: f64) -> usize {
    (0..4)
        .find(|places| {
            let scaled = step * 10_f64.powi(*places);
            (scaled - scaled.round()).abs() < 1e-9
        })
        .unwrap_or(4) as usize
}

#[cfg(test)]
mod tests {
    use maggi_mpv::enhance::Size;

    use super::*;
    use crate::settings::Settings;
    use crate::text::Language;

    const ALL: Capabilities = Capabilities {
        rtx: true,
        hdr: true,
    };

    #[test]
    fn presets_keep_the_framing() {
        let mut picture = Settings::default().picture;
        picture.set("fit", json!("fill"));
        assert!(!picture.is_changed());
        picture.apply_preset("balanced");
        assert_eq!(picture.values.fit, Fit::Fill);
        assert!(!picture.is_changed());
    }

    #[test]
    fn the_framing_decides_the_size() {
        let size_of = |key: &str, value: Value| {
            let mut picture = Settings::default().picture;
            picture.set(key, value);
            size(&picture.values, 1.25, (1600.0, 800.0))
        };
        assert_eq!(size_of("fit", json!("fit")), (1000.0, 800.0));
        assert_eq!(size_of("fit", json!("fill")), (1600.0, 1280.0));
        assert_eq!(size_of("fit", json!("stretch")), (1600.0, 800.0));
        assert_eq!(size_of("zoom", json!(2.0)), (2000.0, 1600.0));
    }

    #[test]
    fn values_snap_to_the_step() {
        assert_eq!(snap(0.5, 3.0, 0.1, 0.284), 1.2);
        assert_eq!(snap(0.5, 2.0, 0.25, 0.5), 1.25);
        assert_eq!(snap(-50.0, 50.0, 1.0, 1.0), 50.0);
        assert_eq!(decimals(0.01), 2);
    }

    #[test]
    fn menus_offer_the_current_value_once() {
        let sharpen = control("sharpen").unwrap();
        assert_eq!(
            choices(sharpen, &json!(30.0)),
            [0.0, 25.0, 30.0, 50.0, 75.0, 100.0].map(Value::from)
        );
        assert_eq!(choices(sharpen, &json!(25.0)).len(), 5);
    }

    #[test]
    fn values_are_written_in_the_language_of_the_user() {
        let radius = control("sharpenRadius").unwrap();
        let german = Language::German.text();
        assert_eq!(display(radius, &json!(1.2), german), "1,2 px");
        let engine = control("engine").unwrap();
        assert_eq!(display(engine, &json!("custom"), german), "Eigene");
    }

    #[test]
    fn a_preset_counts_as_changed_after_the_first_change() {
        let mut picture = Settings::default().picture;
        picture.apply_preset("sharp");
        assert!(!picture.is_changed());
        picture.set("sharpen", json!(10));
        assert!(picture.is_changed());
        assert_eq!(picture.preset.as_deref(), Some("sharp"));
    }

    #[test]
    fn the_target_also_works_with_rtx_alone() {
        let text = Language::English.text();
        let mut settings = EnhanceSettings::default();
        let none = Capabilities::default();
        let key = "targetResolution";
        assert_eq!(
            problem(key, &settings, ALL, text),
            Some(text.needs_custom_or_rtx)
        );
        settings.rtx_super_resolution = true;
        assert_eq!(problem(key, &settings, ALL, text), None);
        assert_eq!(problem(key, &settings, none, text), Some(text.needs_custom));
    }

    #[test]
    fn says_what_the_picture_is_calculated_to() {
        let german = Language::German.text();
        let mut size = PictureSize {
            source: Size {
                width: 1280,
                height: 720,
            },
            calculated: Some(Size {
                width: 2560,
                height: 1440,
            }),
            scale: 2.0,
        };
        assert_eq!(size_texts(&size, german).0, "720p → 1440p");
        size.calculated = None;
        size.scale = 1.0;
        assert_eq!(size_texts(&size, german).0, "720p, Originalgröße");
    }

    #[test]
    fn explains_what_has_no_effect() {
        let text = Language::English.text();
        let mut settings = EnhanceSettings::default();
        assert_eq!(
            group_problem("detail", &settings, ALL, text),
            Some(text.needs_custom)
        );
        assert_eq!(group_problem("engine", &settings, ALL, text), None);
        settings.engine = Engine::Custom;
        assert_eq!(group_problem("detail", &settings, ALL, text), None);
        assert_eq!(
            problem("grainSize", &settings, ALL, text),
            Some(text.needs_grain)
        );
        assert_eq!(problem("grain", &settings, ALL, text), None);
        assert_eq!(problem("targetResolution", &settings, ALL, text), None);
        assert!(problem("rtxHdr", &settings, Capabilities::default(), text).is_some());
    }
}
