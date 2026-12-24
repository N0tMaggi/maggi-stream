//! Picture settings and their translation to mpv.
//!
//! The settings, limits and presets mirror `packages/core/src/enhance.ts`.
//! A test compares both sides.

mod controls;
mod framing;
mod plan;
mod presets;
mod settings;
mod shader;

pub use controls::{Control, ControlKind, controls, groups};
pub use plan::{EnhancePlan, PictureSize, RenderContext, Size, SourceInfo, plan};
pub use presets::{Preset, built_in_presets};
pub use settings::{Aspect, Engine, EnhanceSettings, Fit, TargetResolution, Upscaler};
pub use shader::ShaderFile;
