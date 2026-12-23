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

/// Build instances from outside data with [`EnhanceSettings::sanitize`]. The
/// plain `Deserialize` implementation does not enforce the limits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnhanceSettings {
    pub engine: Engine,
    pub rtx_super_resolution: bool,
    pub rtx_hdr: bool,
    pub upscaler: Upscaler,
    pub render_scale: f64,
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
            engine: Engine::Native,
            rtx_super_resolution: false,
            rtx_hdr: false,
            upscaler: Upscaler::Lanczos,
            render_scale: 1.0,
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
    /// Turns untrusted input into valid settings: unknown keys are ignored,
    /// numbers are clamped, everything unusable falls back to the default.
    pub fn sanitize(input: &Value) -> Self {
        let Ok(mut result) = serde_json::to_value(Self::default()) else {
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
            "engine": "custom", "upscaler": "magic", "renderScale": 9, "sharpen": -4,
            "grain": "50", "gamma": null, "rtxHdr": "yes", "rtxSuperResolution": true,
            "brightness": -500, "unknown": 1,
        }));
        assert_eq!(
            settings,
            EnhanceSettings {
                engine: Engine::Custom,
                rtx_super_resolution: true,
                render_scale: 2.0,
                brightness: -50.0,
                ..Default::default()
            }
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
