//! Where the picture lies on the surface. Follows `packages/core/src/framing.ts`.

use super::settings::{Aspect, EnhanceSettings, Fit};

/// Size of the whole picture in physical pixels. Larger than the surface where
/// it is cut off. mpv always centres it.
pub(super) fn picture_size(
    settings: &EnhanceSettings,
    file_aspect: f64,
    (width, height): (f64, f64),
) -> (f64, f64) {
    let aspect = settings.aspect.ratio().unwrap_or(file_aspect);
    let (by_height, by_width) = (height * aspect, width / aspect);
    let fitted = match settings.fit {
        Fit::Fit => (width.min(by_height), height.min(by_width)),
        Fit::Fill => (width.max(by_height), height.max(by_width)),
        Fit::Stretch => (width, height),
    };
    (fitted.0 * settings.zoom, fitted.1 * settings.zoom)
}

/// The mpv properties behind fit, aspect ratio and zoom.
pub(super) fn options(
    settings: &EnhanceSettings,
    surface: (u32, u32),
    is_cropped: bool,
) -> [(&'static str, String); 6] {
    let yes_no = |on: bool| if on { "yes" } else { "no" }.to_owned();
    let stretch = settings.fit == Fit::Stretch;
    // mpv ignores the zoom without `keepaspect`. A film with the shape of the
    // surface looks the same and can be zoomed.
    let zoomed_stretch = stretch && settings.zoom > 1.0 && surface.0 > 0 && surface.1 > 0;
    let aspect = if zoomed_stretch {
        format!("{}:{}", surface.0, surface.1)
    } else if settings.aspect == Aspect::File {
        "no".to_owned()
    } else {
        settings.aspect.id().to_owned()
    };
    [
        ("keepaspect", yes_no(!stretch || zoomed_stretch)),
        (
            "panscan",
            if settings.fit == Fit::Fill { "1" } else { "0" }.to_owned(),
        ),
        ("video-aspect-override", aspect),
        ("video-zoom", format!("{:.5}", settings.zoom.log2())),
        // These subtitles belong to the picture and would be cut off with it.
        ("sub-ass-force-margins", yes_no(is_cropped)),
        ("stretch-image-subs-to-screen", yes_no(is_cropped)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURFACE: (f64, f64) = (1600.0, 900.0);

    fn settings(fit: Fit, aspect: Aspect, zoom: f64) -> EnhanceSettings {
        EnhanceSettings {
            fit,
            aspect,
            zoom,
            ..Default::default()
        }
    }

    fn values(settings: &EnhanceSettings) -> [String; 4] {
        let [keep, panscan, aspect, zoom, ..] = options(settings, (1600, 900), false);
        [keep.1, panscan.1, aspect.1, zoom.1]
    }

    #[test]
    fn sizes_match_the_web_player() {
        let size = |fit, aspect, zoom| {
            let (width, height) = picture_size(&settings(fit, aspect, zoom), 4.0 / 3.0, SURFACE);
            (width.round(), height.round())
        };
        assert_eq!(size(Fit::Fit, Aspect::File, 1.0), (1200.0, 900.0));
        assert_eq!(size(Fit::Fill, Aspect::File, 1.0), (1600.0, 1200.0));
        assert_eq!(size(Fit::Stretch, Aspect::File, 1.5), (2400.0, 1350.0));
        assert_eq!(size(Fit::Fit, Aspect::Wide, 1.0), (1600.0, 900.0));
        assert_eq!(size(Fit::Fit, Aspect::Scope, 2.0), (3200.0, 1339.0));
    }

    #[test]
    fn translates_to_mpv() {
        assert_eq!(
            values(&settings(Fit::Fit, Aspect::File, 1.0)),
            ["yes", "0", "no", "0.00000"]
        );
        assert_eq!(
            values(&settings(Fit::Fill, Aspect::Scope, 2.0)),
            ["yes", "1", "2.39:1", "1.00000"]
        );
        assert_eq!(
            values(&settings(Fit::Stretch, Aspect::Classic, 1.0)),
            ["no", "0", "4:3", "0.00000"]
        );
        assert_eq!(
            values(&settings(Fit::Stretch, Aspect::Classic, 2.0)),
            ["yes", "0", "1600:900", "1.00000"]
        );
    }
}
