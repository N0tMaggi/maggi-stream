use std::path::Path;

/// Bytes this user can still write to the disk with this folder.
#[cfg(windows)]
pub fn free_space(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let name: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: The name ends with a zero, and Windows accepts null for what is not wanted.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            name.as_ptr(),
            &raw mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

/// Bytes this user can still write to the disk with this folder.
#[cfg(target_os = "linux")]
pub fn free_space(folder: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::mem::MaybeUninit;
    use std::os::unix::ffi::OsStrExt;

    let name = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut info = MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: The name ends with a zero and `info` has room for the answer.
    let ok = unsafe { libc::statvfs(name.as_ptr(), info.as_mut_ptr()) } == 0;
    // SAFETY: Filled in, as the call has worked.
    let info = ok.then(|| unsafe { info.assume_init() })?;
    Some(info.f_bavail * info.f_frsize)
}
