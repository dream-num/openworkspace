//! What the client does with the computer it runs on, and no window: it runs once, starts with the computer, writes a
//! report when it ends unexpectedly and comes back, takes updates, brings the command line with it, shows the system's
//! notifications, and has a sign among the system's own. The rules are in `apps/desktop/DESIGN.md`, "On the computer".

pub mod again;
pub mod command_line;
pub mod installed;
pub mod local;
pub mod motion;
pub mod notify;
pub mod once;
pub mod preset;
pub mod preview;
pub mod reports;
pub mod start_up;
pub mod tray;
pub mod update;
#[cfg(windows)]
pub mod window;

pub use installed::Installed;

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

/// The person's own folder.
pub(crate) fn home() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    ows_client::named_folder(name)
}

/// Takes the client's own folder off the computer, and on macOS those the system keeps for a program of this name.
pub fn forget_all(folder: &Path, id: &str) {
    let _ = fs::remove_dir_all(folder);
    if let Some(library) = home().filter(|_| cfg!(target_os = "macos")) {
        for kept in ["WebKit", "Caches", "HTTPStorages"] {
            let _ = fs::remove_dir_all(library.join("Library").join(kept).join(id));
        }
    }
}

/// How much memory the computer has, in bytes.
pub fn memory() -> Option<u64> {
    #[cfg(unix)]
    {
        // SAFETY: Both only ask the system for a number.
        let (pages, page) = unsafe {
            (
                libc::sysconf(libc::_SC_PHYS_PAGES),
                libc::sysconf(libc::_SC_PAGESIZE),
            )
        };
        u64::try_from(pages)
            .ok()?
            .checked_mul(u64::try_from(page).ok()?)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        // SAFETY: The structure is plain numbers, says its own size and is written by the system alone.
        unsafe {
            let mut state: MEMORYSTATUSEX = std::mem::zeroed();
            state.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            (GlobalMemoryStatusEx(&mut state) != 0).then_some(state.ullTotalPhys)
        }
    }
}

/// Writes a file that only this person reads, whole or not at all.
pub(crate) fn write_own(path: &Path, text: &str) -> io::Result<()> {
    let partial = path.with_extension("part");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&partial)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&partial, path)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_computer_has_memory() {
        let memory = super::memory().unwrap();
        assert!((1 << 30..1 << 50).contains(&memory), "{memory}");
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use std::path::PathBuf;

    /// A folder of the test's own, which goes with it.
    pub struct Folder(pub PathBuf);
    impl Folder {
        pub fn new(name: &str) -> Self {
            let mut random = [0u8; 6];
            getrandom::fill(&mut random).unwrap();
            let unique = random.map(|byte| format!("{byte:02x}")).concat();
            let path = std::env::temp_dir().join(format!("ows-{name}-{unique}"));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
