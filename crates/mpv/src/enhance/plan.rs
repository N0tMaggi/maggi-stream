use serde::Serialize;

use super::framing;
use super::settings::{Engine, EnhanceSettings, Upscaler};
use super::shader::{Pass, ShaderFile};

/// The driver refuses larger factors.
const MAX_RTX_FACTOR: f64 = 4.0;
/// Super Resolution targets up to 4K. Anything beyond is left to the shaders.
const MAX_RTX_WIDTH: f64 = 3840.0;
const MAX_RTX_HEIGHT: f64 = 2160.0;
/// Below this the filter costs GPU time without visible gain.
const MIN_RTX_FACTOR: f64 = 1.02;
/// The limits of `ms_scale` in `parameters.glsl`, reached by tiny windows only.
const MIN_TARGET_SCALE: f64 = 0.05;
const MAX_TARGET_SCALE: f64 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceInfo {
    pub width: u32,
    pub height: u32,
    /// Shape the file asks for. Differs from the size when pixels are not square.
    pub display: (u32, u32),
    pub hdr: bool,
}

/// Everything besides the settings that decides how a picture is rendered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderContext {
    pub source: Option<SourceInfo>,
    /// Size of the video surface in physical pixels.
    pub surface: (u32, u32),
    /// Split position across the visible part of the picture, original on the left.
    pub compare: Option<f64>,
    pub rtx_available: bool,
    pub hdr_display: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

/// What comes in and what it is calculated to. Same shape as `PictureSize` in
/// `packages/core/src/player.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PictureSize {
    /// The film with square pixels.
    pub source: Size,
    /// The part on screen. `None` when nothing but the output scales it.
    pub calculated: Option<Size>,
    /// Calculated pixels per film pixel.
    pub scale: f64,
}

/// What has to be set in mpv.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EnhancePlan {
    /// Value for the `vf` property.
    pub filters: String,
    /// `None` means no shaders at all.
    pub shader: Option<ShaderFile>,
    /// Live shader values. Changing them does not recompile anything.
    pub parameters: Vec<(&'static str, f64)>,
    /// Further mpv properties.
    pub options: Vec<(&'static str, String)>,
    /// What all of this makes of the picture. `None` without a film.
    pub picture: Option<PictureSize>,
}

impl EnhancePlan {
    /// Value for the `glsl-shader-opts` property.
    pub fn parameter_list(&self) -> String {
        let pairs: Vec<String> = self
            .parameters
            .iter()
            .map(|(name, value)| format!("{name}={value:.5}"))
            .collect();
        pairs.join(",")
    }
}

pub fn plan(settings: &EnhanceSettings, context: &RenderContext) -> EnhancePlan {
    let custom = settings.engine == Engine::Custom;
    let rtx_factor = rtx_factor(settings, context);
    let rtx_hdr = settings.rtx_hdr
        && context.rtx_available
        && context.hdr_display
        && context.source.is_some_and(|s| !s.hdr);

    let passes = if custom {
        passes(settings, context)
    } else {
        Vec::new()
    };
    let shader = (!passes.is_empty()).then(|| ShaderFile::build(&passes));
    let mut options = vec![
        (
            "scale",
            match settings.upscaler {
                Upscaler::Bilinear if custom => "bilinear",
                _ => "lanczos",
            }
            .to_owned(),
        ),
        (
            "target-colorspace-hint",
            if rtx_hdr { "yes" } else { "auto" }.to_owned(),
        ),
    ];
    let (visible_width, visible_height) = visible_part(settings, context);
    let is_cropped = visible_width < 1.0 || visible_height < 1.0;
    options.extend(framing::options(settings, context.surface, is_cropped));
    EnhancePlan {
        filters: filters(rtx_factor, rtx_hdr),
        parameters: if shader.is_some() {
            parameters(settings, context)
        } else {
            Vec::new()
        },
        shader,
        options,
        picture: calculated_size(settings, context, rtx_factor),
    }
}

fn filters(rtx_factor: Option<f64>, rtx_hdr: bool) -> String {
    let mut options = Vec::new();
    if let Some(factor) = rtx_factor {
        options.push(format!("scale={factor:.4}:scaling-mode=nvidia"));
    }
    if rtx_hdr {
        options.push("nvidia-true-hdr=yes".to_owned());
    }
    if options.is_empty() {
        String::new()
    } else {
        format!("d3d11vpp={}", options.join(":"))
    }
}

/// Factor that gives the picture its target resolution.
fn rtx_factor(settings: &EnhanceSettings, context: &RenderContext) -> Option<f64> {
    if !settings.rtx_super_resolution || !context.rtx_available {
        return None;
    }
    let (source_width, source_height) = source_size(context)?;
    let factor = (enlargement(settings, context)? * target_scale(settings, context))
        .min(MAX_RTX_FACTOR)
        .min((MAX_RTX_WIDTH / source_width).min(MAX_RTX_HEIGHT / source_height));
    (factor >= MIN_RTX_FACTOR).then_some(factor)
}

/// How much larger than its source the picture is on screen. Films without square
/// pixels or with a changed shape grow differently in both directions. The larger
/// one counts, so that no detail is lost.
fn enlargement(settings: &EnhanceSettings, context: &RenderContext) -> Option<f64> {
    let (source_width, source_height) = source_size(context)?;
    let (width, height) = picture_size(settings, context)?;
    Some((width / source_width).max(height / source_height))
}

/// Size of the part of the picture that is on screen.
fn visible_size(settings: &EnhanceSettings, context: &RenderContext) -> Option<(f64, f64)> {
    let picture = picture_size(settings, context)?;
    let surface = surface_size(context)?;
    Some((picture.0.min(surface.0), picture.1.min(surface.1)))
}

/// Factor from the size on screen to the target resolution. The visible part
/// counts, so zooming in never costs more.
fn target_scale(settings: &EnhanceSettings, context: &RenderContext) -> f64 {
    settings
        .target_resolution
        .size()
        .zip(visible_size(settings, context))
        .map_or(1.0, |(target, visible)| {
            (target.0 / visible.0)
                .min(target.1 / visible.1)
                .clamp(MIN_TARGET_SCALE, MAX_TARGET_SCALE)
        })
}

fn calculated_size(
    settings: &EnhanceSettings,
    context: &RenderContext,
    rtx_factor: Option<f64>,
) -> Option<PictureSize> {
    let (source_width, source_height) = context.source?.display;
    let (width, height) = visible_size(settings, context)?;
    let on_screen = match (settings.engine, rtx_factor) {
        (Engine::Custom, _) => Some(target_scale(settings, context)),
        (Engine::Native, Some(factor)) => Some(factor / enlargement(settings, context)?),
        (Engine::Native, None) => None,
    };
    let picture = picture_size(settings, context)?;
    let film_pixel =
        (picture.0 / f64::from(source_width)).min(picture.1 / f64::from(source_height));
    Some(PictureSize {
        source: Size {
            width: source_width,
            height: source_height,
        },
        calculated: on_screen.map(|scale| Size {
            width: (width * scale).round() as u32,
            height: (height * scale).round() as u32,
        }),
        scale: on_screen.map_or(1.0, |scale| scale * film_pixel),
    })
}

fn source_size(context: &RenderContext) -> Option<(f64, f64)> {
    let source = context.source?;
    (source.width > 0 && source.height > 0)
        .then(|| (f64::from(source.width), f64::from(source.height)))
}

fn surface_size(context: &RenderContext) -> Option<(f64, f64)> {
    let (width, height) = context.surface;
    (width > 0 && height > 0).then(|| (f64::from(width), f64::from(height)))
}

/// Size of the whole picture on screen, including what is cut off.
fn picture_size(settings: &EnhanceSettings, context: &RenderContext) -> Option<(f64, f64)> {
    let (width, height) = context.source?.display;
    let aspect = f64::from(width) / f64::from(height);
    (aspect.is_finite() && aspect > 0.0)
        .then(|| surface_size(context))
        .flatten()
        .map(|surface| framing::picture_size(settings, aspect, surface))
}

/// Share of the picture that is on screen, per direction.
fn visible_part(settings: &EnhanceSettings, context: &RenderContext) -> (f64, f64) {
    let Some(((width, height), surface)) =
        picture_size(settings, context).zip(surface_size(context))
    else {
        return (1.0, 1.0);
    };
    // Less than a pixel is rounding, not a cut.
    let share = |surface: f64, picture: f64| {
        if picture - surface < 1.0 {
            1.0
        } else {
            surface / picture
        }
    };
    (share(surface.0, width), share(surface.1, height))
}

fn passes(settings: &EnhanceSettings, context: &RenderContext) -> Vec<Pass> {
    let color = [
        settings.brightness,
        settings.contrast,
        settings.saturation,
        settings.temperature,
    ]
    .iter()
    .any(|v| *v != 0.0)
        || settings.gamma != 1.0
        || settings.vignette > 0.0;
    let compare = context.compare.is_some();
    [
        (compare, Pass::KeepOriginal),
        (settings.deblock > 0.0, Pass::Deblock),
        (settings.denoise > 0.0, Pass::Denoise),
        (settings.deband > 0.0, Pass::Deband),
        (settings.sharpen > 0.0, Pass::FindBlocks),
        (true, Pass::Upscale(settings.upscaler)),
        (settings.clarity > 0.0, Pass::Clarity),
        (settings.sharpen > 0.0, Pass::Sharpen),
        (true, Pass::Resolve),
        (color, Pass::Color),
        (settings.grain > 0.0, Pass::Grain),
        (compare, Pass::Compare),
    ]
    .into_iter()
    .filter_map(|(active, pass)| active.then_some(pass))
    .collect()
}

fn parameters(settings: &EnhanceSettings, context: &RenderContext) -> Vec<(&'static str, f64)> {
    let (width, height) = source_size(context).unwrap_or((1920.0, 1080.0));
    let (visible_width, visible_height) = visible_part(settings, context);
    let hdr = context.source.is_some_and(|s| s.hdr);
    vec![
        ("ms_source_w", width),
        ("ms_source_h", height),
        ("ms_visible_w", visible_width),
        ("ms_visible_h", visible_height),
        ("ms_scale", target_scale(settings, context)),
        ("ms_deblock", settings.deblock / 100.0),
        ("ms_denoise", settings.denoise / 100.0),
        ("ms_deband", settings.deband / 100.0),
        ("ms_antiring", settings.anti_ringing / 100.0),
        ("ms_sharpen", settings.sharpen / 100.0),
        ("ms_radius", settings.sharpen_radius),
        ("ms_clarity", settings.clarity / 100.0),
        // PQ packs far more brightness into the same code range.
        (
            "ms_grain",
            settings.grain / 100.0 * if hdr { 0.5 } else { 1.0 },
        ),
        ("ms_grain_size", settings.grain_size),
        ("ms_grain_color", settings.grain_color / 100.0),
        ("ms_grain_shadows", settings.grain_shadows / 100.0),
        ("ms_brightness", settings.brightness / 100.0),
        ("ms_contrast", settings.contrast / 100.0),
        ("ms_saturation", settings.saturation / 100.0),
        ("ms_gamma", settings.gamma),
        ("ms_temperature", settings.temperature / 100.0),
        ("ms_vignette", settings.vignette / 100.0),
        ("ms_split", context.compare.unwrap_or(0.0).clamp(0.0, 1.0)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enhance::{Aspect, Fit, TargetResolution, built_in_presets};

    fn context(source: (u32, u32), surface: (u32, u32)) -> RenderContext {
        RenderContext {
            source: Some(SourceInfo {
                width: source.0,
                height: source.1,
                display: source,
                hdr: false,
            }),
            surface,
            compare: None,
            rtx_available: true,
            hdr_display: false,
        }
    }

    fn preset(id: &str) -> EnhanceSettings {
        built_in_presets()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap()
            .settings
    }

    fn parameter(plan: &EnhancePlan, name: &str) -> f64 {
        plan.parameters.iter().find(|(n, _)| *n == name).unwrap().1
    }

    #[test]
    fn original_changes_nothing() {
        let plan = plan(&preset("original"), &context((1920, 1080), (2560, 1440)));
        assert_eq!(plan.filters, "");
        assert_eq!(plan.shader, None);
        assert_eq!(plan.parameter_list(), "");
    }

    #[test]
    fn native_engine_ignores_the_custom_pipeline() {
        let settings = EnhanceSettings {
            sharpen: 80.0,
            ..preset("rtx")
        };
        let plan = plan(&settings, &context((1920, 1080), (2560, 1440)));
        assert_eq!(plan.filters, "d3d11vpp=scale=1.3333:scaling-mode=nvidia");
        assert_eq!(plan.shader, None);
    }

    #[test]
    fn rtx_factor_follows_surface_and_target() {
        let filters =
            |id: &str, source, surface| plan(&preset(id), &context(source, surface)).filters;
        assert_eq!(
            filters("sharp", (1280, 720), (1920, 1080)),
            "d3d11vpp=scale=3.0000:scaling-mode=nvidia"
        );
        // Cinema format: the width decides.
        assert_eq!(
            filters("rtx", (1920, 800), (2560, 1440)),
            "d3d11vpp=scale=1.3333:scaling-mode=nvidia"
        );
        // Not beyond 4K, not beyond factor 4.
        assert_eq!(
            filters("extreme", (1920, 1080), (2560, 1440)),
            "d3d11vpp=scale=2.0000:scaling-mode=nvidia"
        );
        assert_eq!(
            filters("rtx", (320, 180), (2560, 1440)),
            "d3d11vpp=scale=4.0000:scaling-mode=nvidia"
        );
        // Nothing to enlarge.
        assert_eq!(filters("rtx", (3840, 2160), (2560, 1440)), "");
        assert_eq!(filters("rtx", (1920, 1080), (0, 0)), "");
    }

    #[test]
    fn the_target_is_fitted_and_counts_the_visible_part() {
        let calculated = |target, fit, zoom, source, surface| {
            let settings = EnhanceSettings {
                engine: Engine::Custom,
                target_resolution: target,
                fit,
                zoom,
                ..Default::default()
            };
            let context = context(source, surface);
            let plan = plan(&settings, &context);
            let Size { width, height } = plan.picture.unwrap().calculated.unwrap();
            let on_screen = visible_size(&settings, &context).unwrap();
            let shader = on_screen.0 * parameter(&plan, "ms_scale");
            assert_eq!(shader.round() as u32, width);
            (width, height)
        };
        use TargetResolution::{Auto, FullHd, Qhd, Uhd};
        let (hd, qhd) = ((1280, 720), (2560, 1440));
        assert_eq!(calculated(Auto, Fit::Fit, 1.0, hd, qhd), (2560, 1440));
        assert_eq!(calculated(FullHd, Fit::Fit, 1.0, hd, qhd), (1920, 1080));
        assert_eq!(calculated(Uhd, Fit::Fit, 1.0, hd, qhd), (3840, 2160));
        // Neither the window nor the zoom changes the cost of a fixed target.
        assert_eq!(calculated(Qhd, Fit::Fit, 1.0, hd, (801, 700)), (2560, 1440));
        assert_eq!(calculated(Uhd, Fit::Fit, 2.0, hd, qhd), (3840, 2160));
        assert_eq!(
            calculated(Uhd, Fit::Fill, 1.0, (960, 720), qhd),
            (3840, 2160)
        );
        assert_eq!(
            calculated(Uhd, Fit::Fit, 1.0, (960, 720), qhd),
            (2880, 2160)
        );
        assert_eq!(
            calculated(FullHd, Fit::Fit, 1.0, (1920, 800), qhd),
            (1920, 800)
        );
        assert_eq!(
            calculated(FullHd, Fit::Fit, 1.0, (608, 1080), qhd),
            (608, 1080)
        );
    }

    #[test]
    fn reports_what_the_picture_is_calculated_to() {
        let picture = |settings: EnhanceSettings, context: &RenderContext| {
            let picture = plan(&settings, context).picture.unwrap();
            let size = picture.calculated.map(|s| (s.width, s.height));
            (size, (picture.scale * 1000.0).round() / 1000.0)
        };
        let hd = context((1280, 720), (2560, 1440));
        assert_eq!(picture(preset("original"), &hd), (None, 1.0));
        assert_eq!(picture(preset("rtx"), &hd), (Some((2560, 1440)), 2.0));
        assert_eq!(picture(preset("balanced"), &hd), (Some((2560, 1440)), 2.0));
        let rtx_4k = EnhanceSettings {
            target_resolution: TargetResolution::Uhd,
            ..preset("rtx")
        };
        assert_eq!(picture(rtx_4k, &hd), (Some((3840, 2160)), 3.0));
        // The driver stops at factor 4, the shaders go on.
        let small = context((320, 180), (2560, 1440));
        assert_eq!(picture(preset("rtx"), &small), (Some((1280, 720)), 4.0));
        assert_eq!(
            picture(preset("balanced"), &small),
            (Some((2560, 1440)), 8.0)
        );
        // Nothing to enlarge.
        let same = context((2560, 1440), (2560, 1440));
        assert_eq!(picture(preset("rtx"), &same), (None, 1.0));
        assert_eq!(
            picture(preset("balanced"), &same),
            (Some((2560, 1440)), 1.0)
        );
        let zoomed = EnhanceSettings {
            zoom: 2.0,
            ..preset("balanced")
        };
        assert_eq!(picture(zoomed, &same), (Some((2560, 1440)), 2.0));
        // A DVD is stored with 720 columns and shown with 1024.
        let mut dvd = context((720, 576), (1920, 1080));
        dvd.source = dvd.source.map(|source| SourceInfo {
            display: (1024, 576),
            ..source
        });
        assert_eq!(picture(preset("rtx"), &dvd), (Some((1920, 1080)), 1.875));
        let mut nothing = hd;
        nothing.source = None;
        assert_eq!(plan(&preset("rtx"), &nothing).picture, None);
    }

    #[test]
    fn a_target_keeps_the_shader_file() {
        let context = context((1280, 720), (2560, 1440));
        let with_target = |target_resolution| {
            let settings = EnhanceSettings {
                target_resolution,
                ..preset("balanced")
            };
            plan(&settings, &context)
        };
        let auto = with_target(TargetResolution::Auto);
        let uhd = with_target(TargetResolution::Uhd);
        assert_eq!(auto.shader, uhd.shader);
        assert_eq!(parameter(&auto, "ms_scale"), 1.0);
        assert_eq!(parameter(&uhd, "ms_scale"), 1.5);
    }

    #[test]
    fn rtx_factor_covers_the_whole_framed_picture() {
        let factor =
            |settings: EnhanceSettings, context: &RenderContext| plan(&settings, context).filters;
        let classic = context((960, 720), (2560, 1440));
        let framed = |fit, zoom| EnhanceSettings {
            fit,
            zoom,
            ..preset("rtx")
        };
        assert_eq!(
            factor(framed(Fit::Fit, 1.0), &classic),
            "d3d11vpp=scale=2.0000:scaling-mode=nvidia"
        );
        assert_eq!(
            factor(framed(Fit::Fit, 1.25), &classic),
            "d3d11vpp=scale=2.5000:scaling-mode=nvidia"
        );
        assert_eq!(
            factor(framed(Fit::Fill, 1.0), &classic),
            "d3d11vpp=scale=2.6667:scaling-mode=nvidia"
        );
        // DVD: 720 columns are shown 1920 pixels wide.
        let mut dvd = context((720, 576), (1920, 1080));
        dvd.source = dvd.source.map(|source| SourceInfo {
            display: (1024, 576),
            ..source
        });
        assert_eq!(
            factor(preset("rtx"), &dvd),
            "d3d11vpp=scale=2.6667:scaling-mode=nvidia"
        );
    }

    #[test]
    fn shaders_and_subtitles_know_what_is_cut_off() {
        let option = |plan: &EnhancePlan, name: &str| {
            plan.options
                .iter()
                .find(|(n, _)| *n == name)
                .unwrap()
                .1
                .clone()
        };
        let context = context((960, 720), (1600, 900));
        let whole = plan(&preset("balanced"), &context);
        assert_eq!(parameter(&whole, "ms_visible_h"), 1.0);
        assert_eq!(option(&whole, "sub-ass-force-margins"), "no");
        let settings = EnhanceSettings {
            fit: Fit::Fill,
            ..preset("balanced")
        };
        let filled = plan(&settings, &context);
        assert_eq!(parameter(&filled, "ms_visible_w"), 1.0);
        assert_eq!(parameter(&filled, "ms_visible_h"), 0.75);
        assert_eq!(option(&filled, "sub-ass-force-margins"), "yes");
        assert_eq!(option(&filled, "stretch-image-subs-to-screen"), "yes");
        assert_eq!(filled.shader, whole.shader);
        // The changed shape fits the surface, so nothing is missing.
        let widened = EnhanceSettings {
            aspect: Aspect::Wide,
            ..settings
        };
        assert_eq!(
            option(&plan(&widened, &context), "sub-ass-force-margins"),
            "no"
        );
    }

    #[test]
    fn rtx_needs_the_card_and_a_source() {
        let mut context = context((1280, 720), (2560, 1440));
        context.rtx_available = false;
        assert_eq!(plan(&preset("rtx"), &context).filters, "");
        context.rtx_available = true;
        context.source = None;
        assert_eq!(plan(&preset("rtx"), &context).filters, "");
    }

    #[test]
    fn rtx_hdr_only_for_sdr_on_an_hdr_display() {
        let settings = EnhanceSettings {
            rtx_hdr: true,
            ..Default::default()
        };
        let mut context = context((1920, 1080), (1920, 1080));
        assert_eq!(plan(&settings, &context).filters, "");
        context.hdr_display = true;
        let hdr = plan(&settings, &context);
        assert_eq!(hdr.filters, "d3d11vpp=nvidia-true-hdr=yes");
        assert!(
            hdr.options
                .contains(&("target-colorspace-hint", "yes".to_owned()))
        );
        context.source = Some(SourceInfo {
            width: 1920,
            height: 1080,
            display: (1920, 1080),
            hdr: true,
        });
        assert_eq!(plan(&settings, &context).filters, "");
    }

    #[test]
    fn slider_changes_keep_the_shader_file() {
        let context = context((1280, 720), (2560, 1440));
        let a = plan(&preset("balanced"), &context);
        let b = plan(
            &EnhanceSettings {
                sharpen: 77.0,
                ..preset("balanced")
            },
            &context,
        );
        assert_eq!(a.shader, b.shader);
        assert_eq!(parameter(&b, "ms_sharpen"), 0.77);
        assert_ne!(a.parameter_list(), b.parameter_list());
    }

    #[test]
    fn every_mpv_control_has_an_effect() {
        let mut context = context((1280, 720), (2560, 1440));
        context.hdr_display = true;
        let base = EnhanceSettings {
            engine: Engine::Custom,
            sharpen: 10.0,
            clarity: 10.0,
            grain: 10.0,
            ..Default::default()
        };
        let before = plan(&base, &context);
        for control in crate::enhance::controls() {
            let mut value = serde_json::to_value(&base).unwrap();
            value[control.key] = match control.kind {
                crate::enhance::ControlKind::Range { max, .. } => max.into(),
                crate::enhance::ControlKind::Toggle => true.into(),
                crate::enhance::ControlKind::Select { options } => {
                    let current = value[control.key].clone();
                    let other = options.iter().find(|(id, _)| current != *id);
                    other.unwrap().0.into()
                }
            };
            assert_ne!(
                plan(&EnhanceSettings::sanitize(&value), &context),
                before,
                "{}",
                control.key
            );
        }
    }

    #[test]
    fn compare_wraps_the_pipeline() {
        let mut context = context((1280, 720), (2560, 1440));
        context.compare = Some(0.3);
        let source = plan(&preset("balanced"), &context).shader.unwrap().source;
        let keep = source.find("//!SAVE MS_ORIGINAL").unwrap();
        let split = source.find("//!BIND MS_ORIGINAL").unwrap();
        assert!(keep < source.find("DESC maggi deblock").unwrap());
        assert!(split > source.find("DESC maggi sharpen").unwrap());
    }
}
