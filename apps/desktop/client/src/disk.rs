//! The room of the disk that a folder is on.

use std::path::Path;

/// The whole room and what of it is free for the person, in bytes.
#[cfg(unix)]
pub fn room(folder: &Path) -> Option<(u64, u64)> {
    let disk = rustix::fs::statvfs(folder).ok()?;
    let of = |blocks: u64| blocks.saturating_mul(disk.f_frsize);
    Some((of(disk.f_blocks), of(disk.f_bavail)))
}

#[cfg(windows)]
pub fn room(folder: &Path) -> Option<(u64, u64)> {
    use std::{os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let (mut free, mut room) = (0, 0);
    // SAFETY: the name ends with a zero, both numbers live until the call returns, and what is not asked for may be null.
    let told = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut room, ptr::null_mut()) };
    (told != 0).then_some((room, free))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_folder_has_a_disk_with_room() {
        let (room, free) = super::room(&std::env::temp_dir()).unwrap();
        assert!(room >= free && room > 0);
        assert_eq!(
            super::room(std::path::Path::new("/there is no such folder")),
            None
        );
    }
}
