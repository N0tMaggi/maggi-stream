use super::settings::{Engine, EnhanceSettings, TargetResolution, Upscaler};

#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Framing is not part of a preset and has its default here. Apply and compare
    /// them with [`EnhanceSettings::with_framing_of`].
    pub settings: EnhanceSettings,
}

pub fn built_in_presets() -> Vec<Preset> {
    let custom = || EnhanceSettings {
        engine: Engine::Custom,
        rtx_super_resolution: true,
        ..Default::default()
    };
    let preset = |id, name, description, settings| Preset {
        id,
        name,
        description,
        settings,
    };
    vec![
        preset(
            "original",
            "Original",
            "The file as it is.",
            EnhanceSettings::default(),
        ),
        preset(
            "rtx",
            "RTX",
            "Leaves upscaling to the NVIDIA driver.",
            EnhanceSettings {
                rtx_super_resolution: true,
                ..Default::default()
            },
        ),
        preset(
            "balanced",
            "Balanced",
            "Light cleanup and sharpening for most films.",
            EnhanceSettings {
                upscaler: Upscaler::Fsr,
                deblock: 25.0,
                deband: 20.0,
                sharpen: 30.0,
                clarity: 10.0,
                ..custom()
            },
        ),
        preset(
            "sharp",
            "Sharp",
            "Supersampled and clearly sharper.",
            EnhanceSettings {
                target_resolution: TargetResolution::Uhd,
                upscaler: Upscaler::Fsr,
                deblock: 25.0,
                deband: 20.0,
                sharpen: 60.0,
                sharpen_radius: 1.4,
                clarity: 25.0,
                ..custom()
            },
        ),
        preset(
            "extreme",
            "Extreme",
            "Maximum sharpening with grain on top.",
            EnhanceSettings {
                target_resolution: TargetResolution::Uhd,
                upscaler: Upscaler::Ai,
                deblock: 40.0,
                deband: 35.0,
                sharpen: 90.0,
                sharpen_radius: 1.6,
                clarity: 45.0,
                grain: 22.0,
                ..custom()
            },
        ),
        preset(
            "rescue",
            "Low bitrate rescue",
            "For blocky, heavily compressed files.",
            EnhanceSettings {
                upscaler: Upscaler::Fsr,
                deblock: 80.0,
                denoise: 30.0,
                deband: 65.0,
                sharpen: 40.0,
                sharpen_radius: 1.8,
                grain: 18.0,
                ..custom()
            },
        ),
        preset(
            "film",
            "Film",
            "Soft cleanup with visible grain.",
            EnhanceSettings {
                deblock: 20.0,
                deband: 30.0,
                sharpen: 20.0,
                grain: 35.0,
                grain_size: 1.6,
                grain_shadows: 25.0,
                ..custom()
            },
        ),
        preset(
            "anime",
            "Anime",
            "Clean lines and flat areas without banding.",
            EnhanceSettings {
                rtx_super_resolution: false,
                upscaler: Upscaler::Ai,
                deblock: 35.0,
                deband: 60.0,
                sharpen: 35.0,
                anti_ringing: 80.0,
                ..custom()
            },
        ),
    ]
}
