use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::controls::{ControlKind, controls};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    Native,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Upscaler {
    Bilinear,
    Lanczos,
    Fsr,
    Ai,
}

/// What the picture is calculated in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetResolution {
    /// Its size on screen.
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "1080p")]
    FullHd,
    #[serde(rename = "1440p")]
    Qhd,
    #[serde(rename = "4k")]
    Uhd,
}

impl TargetResolution {
    /// The size the visible part of the picture is fitted into.
    pub const fn size(self) -> Option<(f64, f64)> {
        Some(match self {
            Self::Auto => return None,
            Self::FullHd => (1920.0, 1080.0),
            Self::Qhd => (2560.0, 1440.0),
            Self::Uhd => (3840.0, 2160.0),
        })
    }

    /// Up to 0.2 the size was a factor of the size on screen, named `renderScale`.
    fn of_render_scale(scale: f64) -> Self {
        if scale < 1.0 {
            Self::FullHd
        } else if scale < 1.5 {
            Self::Auto
        } else {
            Self::Uhd
        }
    }
}

/// What happens when film and surface have different shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    Fit,
    Fill,
    Stretch,
}

/// Shape of the picture, for films that carry a wrong one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aspect {
    #[serde(rename = "file")]
    File,
    #[serde(rename = "4:3")]
    Classic,
    #[serde(rename = "5:4")]
    Monitor,
    #[serde(rename = "16:9")]
    Wide,
    #[serde(rename = "1.85:1")]
    Cinema,
    #[serde(rename = "2.39:1")]
    Scope,
}

impl Aspect {
    /// The value in the settings, which mpv understands too except for `file`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Classic => "4:3",
            Self::Monitor => "5:4",
            Self::Wide => "16:9",
            Self::Cinema => "1.85:1",
            Self::Scope => "2.39:1",
        }
    }

    /// Width divided by height, `None` for the shape the file asks for.
    pub const fn ratio(self) -> Option<f64> {
        Some(match self {
            Self::File => return None,
            Self::Classic => 4.0 / 3.0,
            Self::Monitor => 5.0 / 4.0,
            Self::Wide => 16.0 / 9.0,
            Self::Cinema => 1.85,
            Self::Scope => 2.39,
        })
    }
}

/// Build instances from outside data with [`EnhanceSettings::sanitize`]. The
/// plain `Deserialize` implementation does not enforce the limits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnhanceSettings {
    pub fit: Fit,
    pub aspect: Aspect,
    pub zoom: f64,
    pub engine: Engine,
    pub rtx_super_resolution: bool,
    pub rtx_hdr: bool,
    pub target_resolution: TargetResolution,
    pub upscaler: Upscaler,
    pub deblock: f64,
    pub denoise: f64,
    pub deband: f64,
    pub sharpen: f64,
    pub sharpen_radius: f64,
    pub clarity: f64,
    pub anti_ringing: f64,
    pub grain: f64,
    pub grain_size: f64,
    pub grain_color: f64,
    pub grain_shadows: f64,
    pub brightness: f64,
    pub contrast: f64,
    pub saturation: f64,
    pub gamma: f64,
    pub temperature: f64,
    pub vignette: f64,
}

impl Default for EnhanceSettings {
    fn default() -> Self {
        Self {
            fit: Fit::Fit,
            aspect: Aspect::File,
            zoom: 1.0,
            engine: Engine::Native,
            rtx_super_resolution: false,
            rtx_hdr: false,
            target_resolution: TargetResolution::Auto,
            upscaler: Upscaler::Lanczos,
            deblock: 0.0,
            denoise: 0.0,
            deband: 0.0,
            sharpen: 0.0,
            sharpen_radius: 1.2,
            clarity: 0.0,
            anti_ringing: 50.0,
            grain: 0.0,
            grain_size: 1.2,
            grain_color: 0.0,
            grain_shadows: 40.0,
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            gamma: 1.0,
            temperature: 0.0,
            vignette: 0.0,
        }
    }
}

impl EnhanceSettings {
    /// These settings with fit, aspect ratio and zoom of `other`. Framing belongs
    /// to the film, so choosing a preset keeps it and comparing with one ignores it.
    #[must_use]
    pub fn with_framing_of(self, other: &Self) -> Self {
        Self {
            fit: other.fit,
            aspect: other.aspect,
            zoom: other.zoom,
            ..self
        }
    }

    /// Turns untrusted input into valid settings: unknown keys are ignored,
    /// numbers are clamped, everything unusable falls back to the default.
    pub fn sanitize(input: &Value) -> Self {
        let old_scale = input.get("renderScale").and_then(Value::as_f64);
        let base = Self {
            target_resolution: old_scale
                .map_or(TargetResolution::Auto, TargetResolution::of_render_scale),
            ..Self::default()
        };
        let Ok(mut result) = serde_json::to_value(base) else {
            return Self::default();
        };
        for control in controls() {
            let Some(value) = input.get(control.key) else {
                continue;
            };
            let valid = match control.kind {
                ControlKind::Range { min, max, .. } => value
                    .as_f64()
                    .map(|number| Value::from(number.clamp(min, max))),
                ControlKind::Toggle => value.is_boolean().then(|| value.clone()),
                ControlKind::Select { options } => value
                    .as_str()
                    .filter(|v| options.iter().any(|(id, _)| id == v))
                    .map(Value::from),
            };
            if let Some(valid) = valid {
                result[control.key] = valid;
            }
        }
        serde_json::from_value(result).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn clamps_and_ignores_invalid_values() {
        let settings = EnhanceSettings::sanitize(&json!({
            "engine": "custom", "upscaler": "magic", "targetResolution": "8k", "sharpen": -4,
            "grain": "50", "gamma": null, "rtxHdr": "yes", "rtxSuperResolution": true,
            "brightness": -500, "unknown": 1, "fit": "crop", "aspect": "2.39:1", "zoom": 0.2,
        }));
        assert_eq!(
            settings,
            EnhanceSettings {
                engine: Engine::Custom,
                rtx_super_resolution: true,
                brightness: -50.0,
                aspect: Aspect::Scope,
                ..Default::default()
            }
        );
    }

    #[test]
    fn every_aspect_is_offered_under_its_id() {
        let control = controls().iter().find(|c| c.key == "aspect").unwrap();
        let ControlKind::Select { options } = control.kind else {
            panic!("not a selection");
        };
        for (id, _) in options {
            let settings = EnhanceSettings::sanitize(&json!({ "aspect": id }));
            assert_eq!(settings.aspect.id(), *id);
        }
    }

    #[test]
    fn presets_leave_the_framing_alone() {
        let current = EnhanceSettings {
            fit: Fit::Fill,
            zoom: 1.3,
            sharpen: 10.0,
            ..Default::default()
        };
        let preset = EnhanceSettings {
            sharpen: 60.0,
            ..Default::default()
        };
        assert_eq!(
            preset.with_framing_of(&current),
            EnhanceSettings {
                sharpen: 60.0,
                ..current
            }
        );
    }

    #[test]
    fn converts_the_render_scale_of_older_versions() {
        let target = |input| EnhanceSettings::sanitize(&input).target_resolution;
        for (scale, expected) in [
            (0.5, TargetResolution::FullHd),
            (0.75, TargetResolution::FullHd),
            (1.0, TargetResolution::Auto),
            (1.25, TargetResolution::Auto),
            (1.5, TargetResolution::Uhd),
            (2.0, TargetResolution::Uhd),
        ] {
            assert_eq!(target(json!({ "renderScale": scale })), expected, "{scale}");
        }
        let both = json!({ "renderScale": 2, "targetResolution": "1440p" });
        assert_eq!(target(both), TargetResolution::Qhd);
        assert_eq!(
            target(json!({ "renderScale": "2" })),
            TargetResolution::Auto
        );
    }

    #[test]
    fn anything_that_is_not_an_object_gives_defaults() {
        for input in [json!(null), json!([1]), json!("x"), json!(3)] {
            assert_eq!(
                EnhanceSettings::sanitize(&input),
                EnhanceSettings::default()
            );
        }
    }

    #[test]
    fn valid_settings_survive_a_round_trip() {
        let settings = EnhanceSettings {
            sharpen: 42.0,
            upscaler: Upscaler::Ai,
            ..Default::default()
        };
        assert_eq!(
            EnhanceSettings::sanitize(&serde_json::to_value(&settings).unwrap()),
            settings
        );
    }
}
