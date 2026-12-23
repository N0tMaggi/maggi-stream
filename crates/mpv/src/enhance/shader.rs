use std::hash::{DefaultHasher, Hash, Hasher};

use super::settings::Upscaler;

/// One step of the pipeline, see the files below `shaders/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    KeepOriginal,
    Deblock,
    Denoise,
    Deband,
    FindBlocks,
    Upscale(Upscaler),
    Clarity,
    Sharpen,
    /// Back to display size after supersampling.
    Resolve,
    Color,
    Grain,
    Compare,
}

macro_rules! shader {
    ($name:literal) => {
        include_str!(concat!("../../shaders/", $name, ".glsl"))
    };
}

impl Pass {
    fn source(self, render_scale: &str) -> String {
        let lanczos = |scale: &str| {
            shader!("scale_lanczos")
                .replace("@LANCZOS@", shader!("lanczos"))
                .replace("@SCALE@", scale)
        };
        let text = match self {
            Self::KeepOriginal => shader!("keep_original"),
            Self::Deblock => shader!("deblock"),
            Self::Denoise => shader!("denoise"),
            Self::Deband => shader!("deband"),
            Self::FindBlocks => shader!("blockiness"),
            Self::Clarity => shader!("clarity"),
            Self::Sharpen => shader!("sharpen"),
            Self::Color => shader!("color"),
            Self::Grain => shader!("grain"),
            Self::Compare => shader!("compare"),
            Self::Resolve => return lanczos("1.00"),
            Self::Upscale(upscaler) => {
                let enlarge = match upscaler {
                    Upscaler::Bilinear => shader!("scale_bilinear"),
                    Upscaler::Lanczos => "",
                    Upscaler::Fsr => shader!("scale_edge"),
                    Upscaler::Ai => shader!("scale_directed"),
                };
                // The others only enlarge. Lanczos also covers shrinking.
                return format!(
                    "{}\n{}",
                    enlarge.replace("@SCALE@", render_scale),
                    lanczos(render_scale)
                );
            }
        };
        text.to_owned()
    }
}

/// A complete mpv user shader. mpv caches shaders by path, so the name changes
/// with the content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderFile {
    pub name: String,
    pub source: String,
}

impl ShaderFile {
    pub(super) fn build(passes: &[Pass], render_scale: f64) -> Self {
        let scale = format!("{render_scale:.2}");
        let mut source = String::from(shader!("parameters"));
        for pass in passes {
            source.push('\n');
            source.push_str(&pass.source(&scale));
        }
        for (marker, text) in [
            ("@COMMON@", shader!("common")),
            ("@BLOCK_STEP@", shader!("block_step")),
            ("@EDGE@", shader!("edge")),
            ("@BLUR@", shader!("blur")),
        ] {
            source = source.replace(marker, text);
        }
        // Git may check the files out with CRLF, which mpv would take as part of a directive.
        let source = source.replace('\r', "");
        let mut hasher = DefaultHasher::new();
        source.hash(&mut hasher);
        Self {
            name: format!("enhance-{:016x}.glsl", hasher.finish()),
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_follows_content() {
        let a = ShaderFile::build(&[Pass::Sharpen], 1.0);
        assert_eq!(a, ShaderFile::build(&[Pass::Sharpen], 1.0));
        assert_ne!(a.name, ShaderFile::build(&[Pass::Grain], 1.0).name);
        let scaled = |s| ShaderFile::build(&[Pass::Upscale(Upscaler::Fsr)], s);
        assert_ne!(scaled(1.0).name, scaled(1.5).name);
        assert!(!scaled(1.5).source.contains('@'));
    }
}
