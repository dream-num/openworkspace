//! The computer's own disk.

#[cfg(target_os = "linux")]
use crate::files::Signs;
use crate::{
    files::{Files, Identity, Kind, Pin, Seen, Sink, Source},
    names::{self, System},
};
#[cfg(windows)]
use crate::{
    files::{Service, Stands},
    placeholder::Placeholders,
};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// `trash` is where removed files go. The client leaves it out and uses the system's; a test names a folder.
#[derive(Clone, Debug, Default)]
pub struct Disk {
    trash: Option<PathBuf>,
    is_plain: bool,
    #[cfg(windows)]
    placeholders: Placeholders,
}

impl Disk {
    /// A disk whose trash is a folder of the caller's.
    pub fn with_trash(folder: impl Into<PathBuf>) -> Self {
        Self {
            trash: Some(folder.into()),
            ..Self::default()
        }
    }
    /// Without files of the system's own that stand for others, as a memory card has none on Windows either.
    #[must_use]
    pub fn plain(self) -> Self {
        Self {
            is_plain: true,
            ..self
        }
    }
}

/// Lets the system forget every folder that it was told of, but these: for the program that removes the client. What only
/// stood for a file in Drive goes with it. Files that are here stay, and are ordinary ones.
pub fn forget_others(but: &[PathBuf]) -> io::Result<()> {
    system::forget_others(but)
}
/// The entry itself, as the engine sees it.
pub(crate) fn look(path: &Path) -> io::Result<Seen> {
    Ok(seen(path, &fs::symlink_metadata(path)?, None))
}
#[cfg(windows)]
pub(crate) use system::{state_of, whole};

struct Written(File);
impl Write for Written {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
impl Sink for Written {
    fn keep(&mut self) -> io::Result<()> {
        self.0.sync_all()
    }
}

fn nanoseconds(time: io::Result<SystemTime>) -> i64 {
    let Ok(time) = time else { return 0 };
    match time.duration_since(UNIX_EPOCH) {
        Ok(since) => since.as_nanos() as i64,
        Err(before) => -(before.duration().as_nanos() as i64),
    }
}

fn seen(path: &Path, about: &Metadata, disk: Option<u64>) -> Seen {
    let kind = if about.is_file() {
        Kind::File
    } else if about.is_symlink() {
        Kind::Link
    } else if about.is_dir() && disk.is_none_or(|disk| system::disk_of(about) == disk) {
        Kind::Folder
    } else {
        Kind::Other
    };
    let born = nanoseconds(about.created());
    let (away, marked) = system::is_away_or_marked(path, about);
    let away = kind == Kind::File && away;
    Seen {
        kind,
        size: if kind == Kind::File { about.len() } else { 0 },
        modified: nanoseconds(about.modified()),
        changed: system::changed(about),
        identity: system::number(path, about).map(|number| Identity { number, born }),
        read_only: system::read_only(about),
        away,
        pin: system::pin(about),
        marked,
    }
}

/// So much of a bin is looked through at most.
const MOST_IN_BIN: usize = 200_000;

/// Which of these files are somewhere in these folders.
fn found_in(mut folders: Vec<PathBuf>, wanted: &[Seen]) -> HashSet<Identity> {
    let mut found = HashSet::new();
    let mut looks = 0;
    let wanted: HashMap<_, _> = wanted.iter().map(|one| (one.identity, one)).collect();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            looks += 1;
            if looks > MOST_IN_BIN || found.len() == wanted.len() {
                return found;
            }
            let path = entry.path();
            let Ok(about) = fs::symlink_metadata(&path) else {
                continue;
            };
            let seen = seen(&path, &about, None);
            let is_one = wanted
                .get(&seen.identity)
                .is_some_and(|one| seen.is_still(one));
            found.extend(seen.identity.filter(|_| is_one));
            if seen.kind == Kind::Folder {
                folders.push(path);
            }
        }
    }
    found
}
/// The same where the system says by itself where a file is now: its path has to go through one of these folders.
#[cfg(any(windows, target_os = "macos"))]
fn found_through(
    bins: &[&str],
    gone: &[Seen],
    path_of: impl Fn(&Identity) -> Option<PathBuf>,
) -> HashSet<Identity> {
    let is_in_bin = |one: &&Seen| {
        let path = one.identity.and_then(|one| path_of(&one));
        path.is_some_and(|path| {
            let through = |folder: std::path::Component| {
                let name = folder.as_os_str();
                bins.iter().any(|bin| name.eq_ignore_ascii_case(bin))
            };
            let is_still = || look(&path).is_ok_and(|now| now.is_still(one));
            path.components().any(through) && is_still()
        })
    };
    let there = gone.iter().filter(is_in_bin);
    there.filter_map(|one| one.identity).collect()
}

/// Renames on a disk that has no way to do it without replacing, such as a memory card or a network folder. A second
/// name of the file fails where something is there. Without second names too, the gap between looking and renaming is
/// a moment.
fn place_in_steps(from: &Path, to: &Path) -> io::Result<()> {
    if fs::hard_link(from, to).is_ok() {
        return match fs::remove_file(from) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                // What cannot leave its place gets no other: a file with two names would be two files.
                let _ = fs::remove_file(to);
                Err(error)
            }
            // Where the old name went by itself, the new one may be the last.
            _ => Ok(()),
        };
    }
    match fs::symlink_metadata(to) {
        Ok(there) if !is_itself(from, to, &there) => Err(io::ErrorKind::AlreadyExists.into()),
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => fs::rename(from, to),
    }
}

/// Whether `to` is another way to write the name that a file has already.
fn is_itself(from: &Path, to: &Path, there: &Metadata) -> bool {
    let name = |path: &Path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        names::key(&name, System::HERE)
    };
    let number = || system::number(from, &fs::symlink_metadata(from).ok()?);
    from.parent() == to.parent()
        && name(from) == name(to)
        && number().is_some_and(|number| system::number(to, there) == Some(number))
}

impl Files for Disk {
    #[cfg(windows)]
    fn serve(&self, root: &Path, service: Service) -> io::Result<()> {
        if self.is_plain {
            return Ok(());
        }
        self.placeholders.serve(root, service)
    }
    #[cfg(windows)]
    fn rest(&self) {
        self.placeholders.rest();
    }
    #[cfg(windows)]
    fn stands(&self) -> Option<&dyn Stands> {
        let is_served = self.placeholders.is_served();
        is_served.then_some(&self.placeholders as &dyn Stands)
    }
    fn may_stand(&self, folder: &Path) -> bool {
        !self.is_plain && system::may_stand(folder)
    }
    #[cfg(windows)]
    fn give_up(&self, root: &Path) -> io::Result<()> {
        self.placeholders.give_up(root)
    }

    #[cfg(target_os = "linux")]
    fn has_signs(&self) -> bool {
        !self.is_plain
    }
    #[cfg(target_os = "linux")]
    fn signs(&self, before: &Signs, now: &Signs) {
        crate::emblems::show(before, now);
    }

    fn look(&self, path: &Path) -> io::Result<Seen> {
        look(path)
    }

    fn list(&self, folder: &Path) -> io::Result<Vec<(OsString, Seen)>> {
        let disk = system::disk_of(&fs::symlink_metadata(folder)?);
        let mut found = vec![];
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            match entry.metadata() {
                Ok(about) => {
                    found.push((entry.file_name(), seen(&entry.path(), &about, Some(disk))));
                }
                // It went between the two questions.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(found)
    }

    fn read(&self, path: &Path) -> io::Result<Box<dyn Source>> {
        Ok(Box::new(File::open(path)?))
    }

    fn write(&self, path: &Path, go_on: bool) -> io::Result<Box<dyn Sink>> {
        let mut options = OpenOptions::new();
        if go_on {
            options.append(true);
        } else {
            options.write(true).create_new(true);
            system::own(&mut options);
        }
        Ok(Box::new(Written(options.open(path)?)))
    }

    fn dress(
        &self,
        path: &Path,
        modified_ms: i64,
        read_only: bool,
        like: Option<&Path>,
    ) -> io::Result<()> {
        let time = Duration::from_millis(modified_ms.unsigned_abs());
        let time = if modified_ms < 0 {
            UNIX_EPOCH - time
        } else {
            UNIX_EPOCH + time
        };
        File::options().write(true).open(path)?.set_modified(time)?;
        if let Some(like) = like.and_then(|like| fs::symlink_metadata(like).ok()) {
            fs::set_permissions(path, like.permissions())?;
        }
        self.set_read_only(path, read_only)
    }

    fn set_read_only(&self, path: &Path, read_only: bool) -> io::Result<()> {
        let about = fs::symlink_metadata(path)?;
        if system::read_only(&about) == read_only || !about.is_file() {
            return Ok(());
        }
        fs::set_permissions(path, system::with_read_only(about.permissions(), read_only))
    }

    fn make_folder(&self, path: &Path) -> io::Result<()> {
        system::make_own_folder(path)
    }

    fn place(&self, from: &Path, to: &Path) -> io::Result<()> {
        if let Some(done) = system::rename_new(from, to) {
            return done;
        }
        place_in_steps(from, to)
    }

    fn replace(&self, new: &Path, target: &Path, old: &Path) -> io::Result<()> {
        if system::exchange(new, target).is_some_and(|done| done.is_ok()) {
            return self.place(new, old);
        }
        self.place(target, old)?;
        self.place(new, target).inspect_err(|_| {
            // Back to what it was. Where this fails too, the start of the engine puts it back (`mend.rs`).
            let _ = self.place(old, target);
        })
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        if cfg!(windows) {
            // Windows removes no file that is only for reading.
            self.set_read_only(path, false)?;
        }
        fs::remove_file(path)
    }

    fn remove_empty_folder(&self, path: &Path) -> io::Result<()> {
        fs::remove_dir(path)
    }

    fn trash(&self, path: &Path) -> io::Result<()> {
        let Some(folder) = &self.trash else {
            return system::trash(path);
        };
        fs::create_dir_all(folder)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let mut number = 1;
        loop {
            match self.place(path, &folder.join(format!("{number} {name}"))) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
                done => return done,
            }
        }
    }

    fn in_bin(&self, root: &Path, gone: &[Seen]) -> HashSet<Identity> {
        match &self.trash {
            Some(folder) => found_in(vec![folder.clone()], gone),
            None => system::in_bin(root, gone),
        }
    }

    fn keep_names(&self, folder: &Path) -> io::Result<()> {
        system::keep_names(folder)
    }

    fn room(&self, path: &Path) -> Option<u64> {
        system::room(path)
    }

    fn held(&self, path: &Path) -> Option<PathBuf> {
        system::held(path)
    }

    fn in_use(&self, path: &Path) -> bool {
        system::in_use(path)
    }
}

#[cfg(unix)]
mod system {
    use super::*;
    use rustix::fs::{CWD, RenameFlags, renameat_with, statvfs};
    use std::{
        fs::Permissions,
        os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    };

    pub fn disk_of(about: &Metadata) -> u64 {
        about.dev()
    }
    pub fn changed(about: &Metadata) -> i64 {
        about.ctime() * 1_000_000_000 + about.ctime_nsec()
    }
    pub fn number(_: &Path, about: &Metadata) -> Option<(u64, u64)> {
        Some((about.ino(), 0))
    }
    pub fn read_only(about: &Metadata) -> bool {
        about.is_file() && about.mode() & 0o200 == 0
    }
    /// Neither macOS nor Linux has files whose bytes are elsewhere for a folder like this one.
    pub fn is_away_or_marked(_: &Path, _: &Metadata) -> (bool, bool) {
        (false, false)
    }
    /// macOS has such files for programs that Apple's own signing let extend the Finder, and Linux has none.
    pub fn may_stand(_: &Path) -> bool {
        false
    }
    pub fn forget_others(_: &[PathBuf]) -> io::Result<()> {
        Ok(())
    }
    pub fn pin(_: &Metadata) -> Pin {
        Pin::None
    }
    pub fn with_read_only(rights: Permissions, read_only: bool) -> Permissions {
        let mode = rights.mode() & 0o7777;
        Permissions::from_mode(if read_only {
            mode & !0o222
        } else {
            mode | 0o200
        })
    }
    pub fn own(options: &mut OpenOptions) {
        options.mode(0o600);
    }
    pub fn make_own_folder(path: &Path) -> io::Result<()> {
        fs::DirBuilder::new().mode(0o700).create(path)
    }

    /// Nothing where the disk cannot do it.
    fn renamed(from: &Path, to: &Path, how: RenameFlags) -> Option<io::Result<()>> {
        use rustix::io::Errno;
        match renameat_with(CWD, from, CWD, to, how) {
            Err(Errno::INVAL | Errno::NOTSUP | Errno::NOSYS) => None,
            done => Some(done.map_err(Into::into)),
        }
    }
    pub fn rename_new(from: &Path, to: &Path) -> Option<io::Result<()>> {
        renamed(from, to, RenameFlags::NOREPLACE)
    }
    pub fn exchange(one: &Path, other: &Path) -> Option<io::Result<()>> {
        renamed(one, other, RenameFlags::EXCHANGE)
    }
    pub fn keep_names(folder: &Path) -> io::Result<()> {
        File::open(folder)?.sync_all()
    }
    pub fn room(path: &Path) -> Option<u64> {
        let disk = statvfs(path).ok()?;
        Some(disk.f_bavail.saturating_mul(disk.f_frsize))
    }
    /// An open file keeps its name from nobody.
    pub fn held(_: &Path) -> Option<PathBuf> {
        None
    }
    #[cfg(target_os = "macos")]
    pub fn in_use(path: &Path) -> bool {
        use std::ffi::{CString, c_char, c_int, c_void};
        // The system's own library, which every program here has.
        unsafe extern "C" {
            fn proc_listpidspath(
                kind: u32,
                of: u32,
                path: *const c_char,
                how: u32,
                found: *mut c_void,
                size: c_int,
            ) -> c_int;
        }
        const ALL: u32 = 1;
        /// Who only waits to hear of changes has it open too.
        const NOT_WATCHING: u32 = 2;
        let Ok(path) = CString::new(path.as_os_str().as_encoded_bytes()) else {
            return false;
        };
        let mut found = [0i32; 64];
        let size = size_of_val(&found) as c_int;
        // SAFETY: the path ends with a zero, `found` is as large as `size` says, and both live until the call returns.
        let used = unsafe {
            let found = found.as_mut_ptr().cast();
            proc_listpidspath(ALL, 0, path.as_ptr(), NOT_WATCHING, found, size)
        };
        let used = usize::try_from(used).unwrap_or(0) / size_of::<i32>();
        let own = std::process::id() as i32;
        let mut others = found[..used.min(found.len())].iter();
        others.any(|program| *program != 0 && *program != own)
    }
    /// What the system says of every program of this person. Of others it says nothing.
    #[cfg(not(target_os = "macos"))]
    pub fn in_use(path: &Path) -> bool {
        let (Ok(file), Some(name)) = (fs::metadata(path), path.file_name()) else {
            return false;
        };
        let own = std::process::id().to_string();
        let programs = fs::read_dir("/proc").into_iter().flatten().flatten();
        let programs = programs.filter(|program| {
            let name = program.file_name();
            let is_number = name.as_encoded_bytes().iter().all(u8::is_ascii_digit);
            is_number && name != own.as_str()
        });
        let mut open = programs.flat_map(|program| {
            let open = fs::read_dir(program.path().join("fd"));
            open.into_iter().flatten().flatten()
        });
        open.any(|open| {
            // The system goes with a file to its new name. Nothing else is asked for, since a network may not answer.
            let open = open.path();
            fs::read_link(&open).is_ok_and(|at| at.file_name() == Some(name))
                && fs::metadata(open)
                    .is_ok_and(|open| (open.dev(), open.ino()) == (file.dev(), file.ino()))
        })
    }

    #[cfg(target_os = "macos")]
    pub fn trash(path: &Path) -> io::Result<()> {
        use objc2_foundation::{NSFileManager, NSURL};
        let name = path.to_str().ok_or(io::ErrorKind::InvalidFilename)?;
        let url = NSURL::fileURLWithPath(&objc2_foundation::NSString::from_str(name));
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, None)
            .map_err(|error| io::Error::other(error.localizedDescription().to_string()))
    }

    /// The Trash of the person, or that of another disk. Whoever may not look into it may still ask what a file is
    /// called by now.
    #[cfg(target_os = "macos")]
    pub fn in_bin(root: &Path, gone: &[Seen]) -> HashSet<Identity> {
        use std::{
            ffi::{OsStr, c_char, c_void},
            os::unix::ffi::OsStrExt,
        };
        // The system's own library, which every program here has.
        unsafe extern "C" {
            fn fsgetpath(path: *mut c_char, size: usize, disk: *const c_void, file: u64) -> isize;
        }
        let Ok(disk) = rustix::fs::statfs(root) else {
            return HashSet::new();
        };
        found_through(&[".Trash", ".Trashes"], gone, |one| {
            let mut path = [0u8; 4096];
            // SAFETY: `path` is as large as is said, and both live until the call returns.
            let size = unsafe {
                let disk = (&raw const disk.f_fsid).cast();
                fsgetpath(path.as_mut_ptr().cast(), path.len(), disk, one.number.0)
            };
            // The last one is a zero.
            let size = usize::try_from(size).ok()?.checked_sub(1)?;
            Some(OsStr::from_bytes(path.get(..size)?).into())
        })
    }
    #[cfg(not(target_os = "macos"))]
    pub fn in_bin(root: &Path, gone: &[Seen]) -> HashSet<Identity> {
        let Ok(disk) = fs::metadata(root).map(|about| about.dev()) else {
            return HashSet::new();
        };
        let user = rustix::process::getuid().as_raw();
        let home = home().map(|home| home.join("Trash/files"));
        let above = root.ancestors();
        let above = above.take_while(|top| fs::metadata(top).is_ok_and(|top| top.dev() == disk));
        let of_disk = above.flat_map(|top| {
            [
                top.join(format!(".Trash-{user}/files")),
                top.join(format!(".Trash/{user}/files")),
            ]
        });
        found_in(home.into_iter().chain(of_disk).collect(), gone)
    }
    /// Where the person's own things of programs are.
    #[cfg(not(target_os = "macos"))]
    fn home() -> Option<PathBuf> {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))
    }

    /// The trash of the freedesktop.org specification, version 1.0: the person's own, or that of the file's disk.
    #[cfg(not(target_os = "macos"))]
    pub fn trash(path: &Path) -> io::Result<()> {
        let disk = fs::symlink_metadata(path)?.dev();
        let home = home().ok_or(io::ErrorKind::NotFound)?;
        let mut own = fs::DirBuilder::new();
        own.recursive(true).mode(0o700);
        let _ = own.create(&home);
        let (trash, top) = if fs::metadata(&home).is_ok_and(|about| about.dev() == disk) {
            (home.join("Trash"), None)
        } else {
            let top = path
                .ancestors()
                .skip(1)
                .take_while(|folder| fs::metadata(folder).is_ok_and(|about| about.dev() == disk))
                .last()
                .ok_or(io::ErrorKind::NotFound)?;
            let user = rustix::process::getuid().as_raw();
            (top.join(format!(".Trash-{user}")), Some(top))
        };
        for folder in ["info", "files"] {
            own.create(trash.join(folder))?;
        }
        let from = top
            .and_then(|top| path.strip_prefix(top).ok())
            .unwrap_or(path);
        let mut address = String::new();
        for byte in std::os::unix::ffi::OsStrExt::as_bytes(from.as_os_str()) {
            match byte {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'.' | b'_' | b'~' => {
                    address.push(*byte as char);
                }
                _ => address.push_str(&format!("%{byte:02X}")),
            }
        }
        let now = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::system());
        let now = now.strftime("%Y-%m-%dT%H:%M:%S").to_string();
        let name = path.file_name().ok_or(io::ErrorKind::InvalidFilename)?;
        for number in 1.. {
            let mut kept = name.to_owned();
            if number > 1 {
                kept.push(format!(".{number}"));
            }
            let mut about = kept.clone();
            about.push(".trashinfo");
            let about = trash.join("info").join(about);
            // Making the note is what reserves the name.
            let mut note = match File::create_new(&about) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                note => note?,
            };
            note.write_all(
                format!("[Trash Info]\nPath={address}\nDeletionDate={now}\n").as_bytes(),
            )?;
            return Disk::default()
                .place(path, &trash.join("files").join(kept))
                .inspect_err(|_| drop(fs::remove_file(&about)));
        }
        unreachable!("numbers do not end")
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::{
        fs::Permissions,
        os::windows::{
            ffi::{OsStrExt, OsStringExt},
            fs::{MetadataExt, OpenOptionsExt},
            io::{AsRawHandle, FromRawHandle, OwnedHandle},
        },
        path::{Component, Prefix},
        ptr,
    };
    use windows_sys::Win32::{
        Foundation::{ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION, INVALID_HANDLE_VALUE},
        Storage::{
            CloudFilters::{
                CF_PLACEHOLDER_STATE, CF_PLACEHOLDER_STATE_IN_SYNC, CF_PLACEHOLDER_STATE_INVALID,
                CF_PLACEHOLDER_STATE_NO_STATES, CF_PLACEHOLDER_STATE_PARTIAL,
                CF_PLACEHOLDER_STATE_PLACEHOLDER, CfGetPlaceholderStateFromAttributeTag,
            },
            FileSystem::{
                DELETE, ExtendedFileIdType, FILE_ATTRIBUTE_PINNED,
                FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
                FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_UNPINNED, FILE_FLAG_BACKUP_SEMANTICS,
                FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_128, FILE_ID_DESCRIPTOR,
                FILE_ID_DESCRIPTOR_0, FILE_SHARE_DELETE, FILE_SHARE_MODE, FILE_SHARE_READ,
                FILE_SHARE_WRITE, FindClose, FindFirstFileW, GetDiskFreeSpaceExW,
                GetFinalPathNameByHandleW, MOVEFILE_WRITE_THROUGH, MoveFileExW, OpenFileById,
                WIN32_FIND_DATAW,
            },
        },
        UI::Shell::{
            FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
            FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW,
        },
    };

    /// How much of a folder is looked through for a file that is open.
    const LOOKS: usize = 5_000;

    /// A folder of another disk is a reparse point, which the standard library calls no folder.
    pub fn disk_of(_: &Metadata) -> u64 {
        0
    }
    pub fn changed(_: &Metadata) -> i64 {
        0
    }
    pub fn number(path: &Path, about: &Metadata) -> Option<(u64, u64)> {
        use file_id::FileId;
        if about.is_symlink() {
            return None;
        }
        match file_id::get_file_id(path).ok()? {
            FileId::Inode {
                device_id,
                inode_number,
            } => Some((inode_number, device_id)),
            FileId::LowRes {
                volume_serial_number,
                file_index,
            } => Some((file_index, volume_serial_number.into())),
            FileId::HighRes { file_id, .. } => Some((file_id as u64, (file_id >> 64) as u64)),
        }
    }
    pub fn read_only(about: &Metadata) -> bool {
        about.is_file() && about.permissions().readonly()
    }
    pub use crate::placeholder::{forget_others, may_stand};

    /// What Cloud Files says about a file or a folder, as a sum of `CF_PLACEHOLDER_STATE`.
    pub fn state_of(path: &Path) -> CF_PLACEHOLDER_STATE {
        let path = whole(path);
        let mut found = WIN32_FIND_DATAW::default();
        // SAFETY: the name ends with a zero, and the search is ended before anything else is done with it.
        unsafe {
            let search = FindFirstFileW(path.as_ptr(), &mut found);
            if search == INVALID_HANDLE_VALUE {
                return CF_PLACEHOLDER_STATE_NO_STATES;
            }
            FindClose(search);
            // The second number is the kind of reparse point, where it is one.
            CfGetPlaceholderStateFromAttributeTag(found.dwFileAttributes, found.dwReserved0)
        }
    }
    /// Whether bytes of a file are elsewhere, all of them or some, and whether it is shown as one that is in step.
    /// Every file of Windows' own that stands for another, or did, is a reparse point.
    pub fn is_away_or_marked(path: &Path, about: &Metadata) -> (bool, bool) {
        if about.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 || about.is_symlink() {
            return (false, false);
        }
        let state = state_of(path);
        let is = |state: CF_PLACEHOLDER_STATE, one| state & one != 0;
        if state == CF_PLACEHOLDER_STATE_INVALID || !is(state, CF_PLACEHOLDER_STATE_PLACEHOLDER) {
            // Another program than this has files elsewhere too.
            let recalled = FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN;
            return (about.file_attributes() & recalled != 0, false);
        }
        (
            is(state, CF_PLACEHOLDER_STATE_PARTIAL),
            is(state, CF_PLACEHOLDER_STATE_IN_SYNC),
        )
    }
    /// What Explorer's menu says: "Always keep on this device" and "Free up space".
    pub fn pin(about: &Metadata) -> Pin {
        match about.file_attributes() {
            attributes if attributes & FILE_ATTRIBUTE_PINNED != 0 => Pin::Kept,
            attributes if attributes & FILE_ATTRIBUTE_UNPINNED != 0 => Pin::Freed,
            _ => Pin::None,
        }
    }
    pub fn with_read_only(mut rights: Permissions, read_only: bool) -> Permissions {
        rights.set_readonly(read_only);
        rights
    }
    /// A new file gets the rights of the folder it is made in, which is the person's own.
    pub fn own(_: &mut OpenOptions) {}
    pub fn make_own_folder(path: &Path) -> io::Result<()> {
        fs::create_dir(path)
    }
    /// The path as the system's own calls take it, however long it is. With the prefix that allows this they take
    /// nothing but `\` between the names.
    pub fn whole(path: &Path) -> Vec<u16> {
        let plain: PathBuf = path.components().collect();
        let plain = plain.as_os_str().encode_wide();
        let (prefix, skip) = match path.components().next() {
            Some(Component::Prefix(prefix)) => match prefix.kind() {
                Prefix::Disk(_) => (r"\\?\", 0),
                Prefix::UNC(..) => (r"\\?\UNC", 1),
                _ => ("", 0),
            },
            _ => ("", 0),
        };
        let prefix = prefix.encode_utf16();
        prefix.chain(plain.skip(skip)).chain([0]).collect()
    }
    /// One step, which happens whole or not at all: a file that a program holds keeps its name and gets no second one.
    pub fn rename_new(from: &Path, to: &Path) -> Option<io::Result<()>> {
        let (from, to) = (whole(from), whole(to));
        // SAFETY: both names end with a zero and live until the call returns.
        let moved = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) };
        Some(if moved == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        })
    }
    pub fn exchange(_: &Path, _: &Path) -> Option<io::Result<()>> {
        None
    }
    /// Asks for a file as one who moves it. A folder does not move while anything in it is open, so what is in it is
    /// asked for as its only user.
    pub fn held(path: &Path) -> Option<PathBuf> {
        let whole = fs::symlink_metadata(path).ok()?;
        if whole.is_file() {
            let shared = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
            return (!is_free(path, shared)).then(|| path.to_owned());
        }
        let mut waiting = vec![path.to_owned()];
        for _ in 0..LOOKS {
            let path = waiting.pop()?;
            let Ok(about) = fs::symlink_metadata(&path) else {
                continue;
            };
            if about.is_dir() {
                let inside = fs::read_dir(&path).into_iter().flatten().flatten();
                waiting.extend(inside.map(|entry| entry.path()));
            } else if about.is_file() && !is_free(&path, 0) {
                return Some(path);
            }
        }
        None
    }
    /// Whether a file can be had for removal while others have these rights.
    fn is_free(path: &Path, share: FILE_SHARE_MODE) -> bool {
        let mut asked = OpenOptions::new();
        let asked = asked.access_mode(DELETE).share_mode(share).open(path);
        let code = asked.err().and_then(|error| error.raw_os_error());
        code.is_none_or(|code| {
            ![ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION].contains(&(code as u32))
        })
    }
    pub fn in_use(path: &Path) -> bool {
        !is_free(path, 0)
    }
    /// NTFS keeps names in its journal; a folder cannot be flushed.
    pub fn keep_names(_: &Path) -> io::Result<()> {
        Ok(())
    }
    pub fn room(path: &Path) -> Option<u64> {
        let (path, mut room) = (whole(path), 0);
        // SAFETY: the name ends with a zero, both live until the call returns, and what is not asked for may be null.
        let told = unsafe {
            GetDiskFreeSpaceExW(path.as_ptr(), &mut room, ptr::null_mut(), ptr::null_mut())
        };
        (told != 0).then_some(room)
    }
    /// The Recycle Bin of the disk, where a file keeps its number and gets another name.
    pub fn in_bin(root: &Path, gone: &[Seen]) -> HashSet<Identity> {
        let mut disk = OpenOptions::new();
        disk.access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
        let Ok(disk) = disk.open(root) else {
            return HashSet::new();
        };
        found_through(&["$Recycle.Bin"], gone, |one| {
            let number = u128::from(one.number.1) << 64 | u128::from(one.number.0);
            let what = FILE_ID_DESCRIPTOR {
                dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32,
                Type: ExtendedFileIdType,
                Anonymous: FILE_ID_DESCRIPTOR_0 {
                    ExtendedFileId: FILE_ID_128 {
                        Identifier: number.to_le_bytes(),
                    },
                },
            };
            let all = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
            let mut name = [0u16; 1024];
            // SAFETY: everything that is passed lives until its call returns, `name` is as large as is said, and the
            // handle is closed once, by its owner.
            let size = unsafe {
                let how = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
                let file = OpenFileById(disk.as_raw_handle(), &what, 0, all, ptr::null(), how);
                if file == INVALID_HANDLE_VALUE {
                    return None;
                }
                let file = OwnedHandle::from_raw_handle(file);
                let most = name.len() as u32;
                GetFinalPathNameByHandleW(file.as_raw_handle(), name.as_mut_ptr(), most, 0)
            };
            Some(OsString::from_wide(name.get(..size as usize)?).into())
        })
    }

    pub fn trash(path: &Path) -> io::Result<()> {
        // The list of names ends with two zeros.
        let names: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
        // Without the warning, what does not fit into the Recycle Bin would be gone for good and nobody told.
        let how =
            FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING;
        let mut asked = SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: names.as_ptr(),
            fFlags: how as u16,
            ..Default::default()
        };
        // SAFETY: the structure is whole, and the names live until the call returns.
        let answer = unsafe { SHFileOperationW(&mut asked) };
        if answer != 0 || asked.fAnyOperationsAborted != 0 {
            return Err(io::Error::other(format!(
                "the Recycle Bin did not take it ({answer})"
            )));
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// As on a disk that knows no renaming that replaces nothing.
    #[test]
    fn a_file_that_cannot_leave_its_place_gets_no_second_name() {
        let place = std::env::temp_dir().join(format!("ows-sync-steps-{}", std::process::id()));
        let (from, to) = (place.join("from"), place.join("to"));
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&to).unwrap();
        let (old, new) = (from.join("a.log"), to.join("b.log"));
        fs::write(&old, "work").unwrap();
        // Nothing leaves a folder that cannot be written to.
        fs::set_permissions(&from, fs::Permissions::from_mode(0o500)).unwrap();
        let refused = place_in_steps(&old, &new).unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
        assert!(old.exists() && !new.exists());
        fs::set_permissions(&from, fs::Permissions::from_mode(0o700)).unwrap();
        place_in_steps(&old, &new).unwrap();
        assert!(!old.exists());

        // What is in the place of another stays, and a name can change its case alone.
        fs::write(&old, "other").unwrap();
        let refused = place_in_steps(&old, &new).unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&new).unwrap(), b"work");
        place_in_steps(&new, &to.join("B.log")).unwrap();
        let name = fs::read_dir(&to).unwrap().next().unwrap().unwrap();
        assert_eq!(name.file_name(), "B.log");
        fs::remove_dir_all(&place).unwrap();
    }
}
