use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ControlKind {
    Range {
        min: f64,
        max: f64,
        step: f64,
        unit: &'static str,
    },
    Toggle,
    Select {
        options: &'static [(&'static str, &'static str)],
    },
}

/// Describes one setting for user interfaces, like `ENHANCE_CONTROLS`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Control {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    #[serde(flatten)]
    pub kind: ControlKind,
}

/// Group id and label in display order.
pub const fn groups() -> &'static [(&'static str, &'static str)] {
    &[
        ("frame", "Picture format"),
        ("engine", "Engine"),
        ("scaling", "Upscaling"),
        ("cleanup", "Cleanup"),
        ("detail", "Detail"),
        ("grain", "Film grain"),
        ("color", "Color"),
    ]
}

const PERCENT: ControlKind = range(0.0, 100.0, 1.0, "");

const fn range(min: f64, max: f64, step: f64, unit: &'static str) -> ControlKind {
    ControlKind::Range {
        min,
        max,
        step,
        unit,
    }
}

const fn control(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    description: &'static str,
    kind: ControlKind,
) -> Control {
    Control {
        key,
        group,
        label,
        description,
        kind,
    }
}

pub const fn controls() -> &'static [Control] {
    const {
        &[
            control(
                "fit",
                "frame",
                "Framing",
                "What happens when film and screen have different shapes.",
                ControlKind::Select {
                    options: &[("fit", "Fit"), ("fill", "Fill"), ("stretch", "Stretch")],
                },
            ),
            control(
                "aspect",
                "frame",
                "Aspect ratio",
                "Corrects films that look squashed or stretched.",
                ControlKind::Select {
                    options: &[
                        ("file", "As in the file"),
                        ("4:3", "4:3"),
                        ("5:4", "5:4"),
                        ("16:9", "16:9"),
                        ("1.85:1", "1.85:1"),
                        ("2.39:1", "2.39:1"),
                    ],
                },
            ),
            control(
                "zoom",
                "frame",
                "Zoom",
                "Enlarges the picture to push black bars out of view.",
                range(1.0, 2.0, 0.01, "×"),
            ),
            control(
                "engine",
                "engine",
                "Engine",
                "Who improves the picture.",
                ControlKind::Select {
                    options: &[("native", "Driver"), ("custom", "Custom")],
                },
            ),
            control(
                "rtxSuperResolution",
                "engine",
                "RTX Super Resolution",
                "Needs an RTX card and Super Resolution switched on in the NVIDIA app.",
                ControlKind::Toggle,
            ),
            control(
                "rtxHdr",
                "engine",
                "RTX HDR",
                "Converts SDR to HDR. Needs an HDR display with HDR enabled in Windows.",
                ControlKind::Toggle,
            ),
            control(
                "targetResolution",
                "scaling",
                "Target resolution",
                "How finely the picture is calculated.",
                ControlKind::Select {
                    options: &[
                        ("auto", "Automatic"),
                        ("1080p", "1080p"),
                        ("1440p", "1440p"),
                        ("4k", "4K"),
                    ],
                },
            ),
            control(
                "upscaler",
                "scaling",
                "Upscaler",
                "How missing pixels are filled in.",
                ControlKind::Select {
                    options: &[
                        ("bilinear", "Bilinear"),
                        ("lanczos", "Lanczos"),
                        ("fsr", "Edge adaptive"),
                        ("ai", "Edge directed"),
                    ],
                },
            ),
            control(
                "antiRinging",
                "scaling",
                "Anti-ringing",
                "Suppresses halos next to hard edges.",
                PERCENT,
            ),
            control(
                "deblock",
                "cleanup",
                "Deblock",
                "Smooths the square blocks left by heavy compression.",
                PERCENT,
            ),
            control(
                "denoise",
                "cleanup",
                "Denoise",
                "Removes noise. High values soften fine texture.",
                PERCENT,
            ),
            control(
                "deband",
                "cleanup",
                "Deband",
                "Smooths visible steps in skies and dark gradients.",
                PERCENT,
            ),
            control(
                "sharpen",
                "detail",
                "Sharpen",
                "Strengthens edges that are already there.",
                PERCENT,
            ),
            control(
                "sharpenRadius",
                "detail",
                "Sharpen radius",
                "Small for fine detail, large for soft sources.",
                range(0.5, 3.0, 0.1, "px"),
            ),
            control(
                "clarity",
                "detail",
                "Clarity",
                "Raises local contrast in textures and faces.",
                PERCENT,
            ),
            control(
                "grain",
                "grain",
                "Amount",
                "Animated film grain. Hides smoothing and banding.",
                PERCENT,
            ),
            control(
                "grainSize",
                "grain",
                "Size",
                "Size of a single grain.",
                range(0.5, 4.0, 0.1, "px"),
            ),
            control(
                "grainColor",
                "grain",
                "Color",
                "0 is monochrome, 100 is fully colored.",
                PERCENT,
            ),
            control(
                "grainShadows",
                "grain",
                "Shadow bias",
                "Moves grain from the whole picture into the shadows.",
                PERCENT,
            ),
            control(
                "brightness",
                "color",
                "Brightness",
                "Shifts overall brightness.",
                range(-50.0, 50.0, 1.0, ""),
            ),
            control(
                "contrast",
                "color",
                "Contrast",
                "Spreads or compresses tones.",
                range(-50.0, 50.0, 1.0, ""),
            ),
            control(
                "saturation",
                "color",
                "Saturation",
                "Color intensity.",
                range(-100.0, 100.0, 1.0, ""),
            ),
            control(
                "gamma",
                "color",
                "Gamma",
                "Above 1 lifts the midtones.",
                range(0.5, 2.0, 0.01, ""),
            ),
            control(
                "temperature",
                "color",
                "Temperature",
                "Negative is cooler, positive is warmer.",
                range(-100.0, 100.0, 1.0, ""),
            ),
            control(
                "vignette",
                "color",
                "Vignette",
                "Darkens the corners.",
                PERCENT,
            ),
        ]
    }
}
