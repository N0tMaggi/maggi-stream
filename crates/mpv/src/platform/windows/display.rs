//! What the graphics hardware can do.

use std::ptr;

use windows_sys::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS,
    QueryDisplayConfig,
};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{
    DISPLAY_DEVICEW, EnumDisplayDevicesW, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MONITORINFOEXW, MonitorFromWindow,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NvidiaAdapter {
    pub name: String,
    /// RTX Video needs an RTX card. Whether the feature is switched on in the
    /// NVIDIA app cannot be found out.
    pub rtx: bool,
}

pub fn nvidia_adapter() -> Option<NvidiaAdapter> {
    let mut found: Option<NvidiaAdapter> = None;
    for index in 0.. {
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: `device` is writable and carries its size.
        if unsafe { EnumDisplayDevicesW(ptr::null(), index, &mut device, 0) } == 0 {
            break;
        }
        let name = from_wide(&device.DeviceString);
        if name.starts_with("NVIDIA") {
            let rtx = name.contains("RTX");
            if found.as_ref().is_none_or(|best| rtx && !best.rtx) {
                found = Some(NvidiaAdapter { name, rtx });
            }
        }
    }
    found
}

/// Whether Windows currently drives the monitor showing `window` in HDR.
pub fn hdr_active(window: isize) -> bool {
    device_name(window as HWND).is_some_and(|name| hdr_active_on(&name).unwrap_or(false))
}

fn device_name(window: HWND) -> Option<String> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: the monitor handle is checked by the callee, `info` carries its size.
    let ok = unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>())
    };
    (ok != 0).then(|| from_wide(&info.szDevice))
}

fn hdr_active_on(device: &str) -> Option<bool> {
    let (mut path_count, mut mode_count) = (0, 0);
    // SAFETY: both counters are writable.
    let status = unsafe {
        GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
    };
    if status != 0 {
        return None;
    }
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
    // SAFETY: both buffers have the announced number of elements.
    let status = unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            ptr::null_mut(),
        )
    };
    if status != 0 {
        return None;
    }
    paths.truncate(path_count as usize);

    paths.iter().find_map(|path| {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            },
            ..Default::default()
        };
        // SAFETY: the header describes the structure it is part of.
        let status = unsafe { DisplayConfigGetDeviceInfo(&mut source.header) };
        if status != 0 || from_wide(&source.viewGdiDeviceName) != device {
            return None;
        }
        let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
                size: size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            },
            ..Default::default()
        };
        // SAFETY: as above.
        let status = unsafe { DisplayConfigGetDeviceInfo(&mut color.header) };
        // SAFETY: every bit pattern of the union is a valid integer.
        let flags = unsafe { color.Anonymous.value };
        // Bit 1 is `advancedColorEnabled`, bit 2 `wideColorEnforced` (SDR with color management).
        (status == 0).then_some(flags & 0b10 != 0 && flags & 0b100 == 0)
    })
}

fn from_wide(text: &[u16]) -> String {
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}
