//! What the graphics hardware can do. NVIDIA offers RTX Video only on Windows,
//! and X11 cannot show HDR.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NvidiaAdapter {
    pub name: String,
    pub rtx: bool,
}

pub fn nvidia_adapter() -> Option<NvidiaAdapter> {
    None
}

pub fn hdr_active(_window: isize) -> bool {
    false
}
