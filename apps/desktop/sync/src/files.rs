//! The computer's files, as the engine needs them. Everything that touches the file system goes through `Files`: the
//! disk in the client, and in the tests a file system in memory that fails at any step.
//!
//! A system that has files of its own whose bytes are elsewhere says so with `Stands`: Cloud Files on Windows
//! (`placeholder.rs`), and File Provider on macOS once the client is signed for it. Everywhere else a small file that
//! says so by its name stands for the one in Drive (`stand.rs`).

use crate::{
    names::System,
    nearby::Nearby,
    pace::Way,
    remote::{Entry, Id, Remote},
    report::Moving,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    hash::{Hash, Hasher},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    File,
    Folder,
    /// A symbolic link. It is never followed: what it leads to may be anywhere.
    Link,
    /// A device, a pipe, a folder of another disk.
    Other,
}
impl Kind {
    /// Whether it is nothing that is synced, and is not looked into.
    pub fn is_passed(self) -> bool {
        matches!(self, Self::Link | Self::Other)
    }
}

/// Whether nothing is at the path that was asked for, also where one of its folders is a file by now.
pub(crate) fn is_absent(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

/// What a file is, whatever it is called. A number of the file system is given again after a file is gone, so the
/// time it was made belongs to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Identity {
    pub number: (u64, u64),
    pub born: i64,
}

impl Seen {
    /// Whether it is that file, wherever it is by now, and nobody wrote into it. Its number alone may be another's.
    pub(crate) fn is_still(&self, other: &Self) -> bool {
        let about = |seen: &Self| (seen.kind, seen.size, seen.modified, seen.identity);
        self.identity.is_some() && about(self) == about(other)
    }
}

/// What the person told the system to do with an entry's bytes, where it asks for that itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pin {
    #[default]
    None,
    /// Always keep them here.
    Kept,
    /// Free up their space.
    Freed,
}

/// What the system says about an entry without reading it. Two equal ones mean that nobody wrote in between: what is
/// only shown of it, as a mark in a list, is not compared.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Seen {
    pub kind: Kind,
    pub size: u64,
    /// When it was written, in nanoseconds since 1970.
    pub modified: i64,
    /// When anything about it changed, which no program can set back. Zero where the system has none.
    pub changed: i64,
    pub identity: Option<Identity>,
    pub read_only: bool,
    /// Its bytes are only in Drive, all of them or some. What is here is the system's own stand-in for them. A program
    /// that reads it gets them from there; the engine never reads it.
    #[serde(default)]
    pub away: bool,
    #[serde(default)]
    pub pin: Pin,
    /// The system shows it as one that is in step with Drive.
    #[serde(default)]
    pub marked: bool,
}
impl Seen {
    fn compared(&self) -> impl PartialEq + Hash {
        let Self {
            kind,
            size,
            modified,
            changed,
            identity,
            read_only,
            away,
            pin: _,
            marked: _,
        } = *self;
        let what = (kind, read_only, away);
        (what, size, modified, changed, identity)
    }
}
impl PartialEq for Seen {
    fn eq(&self, other: &Self) -> bool {
        self.compared() == other.compared()
    }
}
impl Eq for Seen {}
impl Hash for Seen {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.compared().hash(state);
    }
}

pub trait Source: Read + Seek + Send {}
impl<T: Read + Seek + Send> Source for T {}

/// A file that is being written.
pub trait Sink: Write + Send {
    /// Everything that was written is on the disk when this returns.
    fn keep(&mut self) -> io::Result<()>;
}

/// A sign at a file or a folder in the system's own windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sign {
    /// It is kept in step.
    InStep,
    /// The person is to do something about it, or about something in it.
    Attention,
}
pub type Signs = BTreeMap<PathBuf, Sign>;

/// What fetches the bytes of a file that a program opens, while the client runs.
#[derive(Clone)]
pub struct Service {
    pub remote: Arc<dyn Remote>,
    /// The way that all bytes share, with the person's limits.
    pub pace: Arc<Way>,
    /// Computers in the same network that may have the file too.
    pub nearby: Nearby,
    /// What is on its way, for the interface.
    pub moving: Arc<Mutex<BTreeMap<String, Moving>>>,
    pub tell: Arc<dyn Fn(Opened) + Send + Sync>,
}
/// What came of a program opening a file whose bytes were only in Drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// All of them are here now.
    Here(PathBuf),
    /// Drive has another version by now, or none.
    Overtaken(Id),
}

/// Files of the system's own whose bytes are only in Drive. They have the file's name, size and time, and a program that
/// opens one gets the bytes from Drive.
pub trait Stands: Send + Sync {
    /// Makes one for a version of an entry. Fails with `AlreadyExists` where something is there.
    fn make(&self, path: &Path, of: &Entry, read_only: bool) -> io::Result<()>;
    /// Lets the one that is there stand for another version, in one step.
    fn renew(&self, path: &Path, of: &Entry, read_only: bool) -> io::Result<()>;
    /// Which entry and which version of it a file stands for, whether its bytes are here or not.
    fn of(&self, path: &Path) -> Option<(Id, i64)>;
    /// Whether somebody wrote into a file since it was in step. No program can hide that by setting the time back.
    fn is_written(&self, path: &Path) -> bool;
    /// Gives up the bytes of a file that is as `seen`, in one step, and leaves what stands for this version. Fails
    /// where a program has it open or somebody wrote into it.
    fn free(&self, path: &Path, id: &str, revision: i64, seen: &Seen) -> io::Result<()>;
    /// Frees the space of one that is only partly here, since its way broke or nobody wanted the rest.
    fn empty(&self, path: &Path) -> io::Result<()> {
        let _ = path;
        Ok(())
    }
    /// Shows a file that is as `seen`, or a folder, as one that is in step, and what the person wants of it. The
    /// system may give up the bytes of a file that is in step by itself, so it fails where somebody wrote into it.
    fn mark(
        &self,
        path: &Path,
        id: &str,
        revision: i64,
        pin: Pin,
        seen: Option<&Seen>,
    ) -> io::Result<()>;
}

pub trait Files: Send + Sync {
    fn system(&self) -> System {
        System::HERE
    }
    /// Lets the system know the synced folder, where it has files whose bytes are elsewhere, and answers what programs
    /// ask of these from then on. Asked again, it goes on with the new service.
    fn serve(&self, _root: &Path, _service: Service) -> io::Result<()> {
        Ok(())
    }
    /// Nobody answers what programs ask from now on, since syncing ended. The system still knows the folder.
    fn rest(&self) {}
    /// The files of the system's own that stand for others. None where it has no such thing for the folder that is
    /// served.
    fn stands(&self) -> Option<&dyn Stands> {
        None
    }
    /// Whether the system has such files for this folder, which is not served yet.
    fn may_stand(&self, _folder: &Path) -> bool {
        false
    }
    /// The system forgets the folder. What only stood for a file in Drive is gone afterwards, and everything else is
    /// an ordinary file.
    fn give_up(&self, _root: &Path) -> io::Result<()> {
        Ok(())
    }
    /// Whether a program can ask the system to show signs at files in its own windows. Where the system has files that
    /// stand for others it shows signs at them by itself.
    fn has_signs(&self) -> bool {
        false
    }
    /// Shows these signs, and none any more at what is only in those from before.
    fn signs(&self, _before: &Signs, _now: &Signs) {}
    /// The entry itself, never what a symbolic link leads to.
    fn look(&self, path: &Path) -> io::Result<Seen>;
    fn list(&self, folder: &Path) -> io::Result<Vec<(OsString, Seen)>>;
    fn read(&self, path: &Path) -> io::Result<Box<dyn Source>>;
    /// A new file only this person reads and writes, or one that is there to go on with at its end.
    fn write(&self, path: &Path, go_on: bool) -> io::Result<Box<dyn Sink>>;
    /// Gives a file its time and, for one that is only for reading, takes away the right to write. `like` is the file
    /// it takes the place of, whose other rights it gets.
    fn dress(
        &self,
        path: &Path,
        modified_ms: i64,
        read_only: bool,
        like: Option<&Path>,
    ) -> io::Result<()>;
    fn set_read_only(&self, path: &Path, read_only: bool) -> io::Result<()>;
    fn make_folder(&self, path: &Path) -> io::Result<()>;
    /// Renames, and fails with `AlreadyExists` where something is at `to`: it never replaces. Where it fails, the file
    /// has the one name it had.
    fn place(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Puts `new` where `target` is. What was there is afterwards at `old`, whoever wrote it and whenever. A break in
    /// between leaves both, under two of the three names.
    fn replace(&self, new: &Path, target: &Path, old: &Path) -> io::Result<()>;
    /// Removes a file for good. Only for what the engine made itself, and for what it has just compared.
    fn remove(&self, path: &Path) -> io::Result<()>;
    fn remove_empty_folder(&self, path: &Path) -> io::Result<()>;
    /// Moves a file or a folder with everything in it to the system's trash.
    fn trash(&self, path: &Path) -> io::Result<()>;
    /// Which of these files, that were in the folder and are gone from it, are in the system's bin now. The others
    /// are somewhere else, or nowhere.
    fn in_bin(&self, root: &Path, gone: &[Seen]) -> HashSet<Identity>;
    /// The names in a folder are on the disk when this returns.
    fn keep_names(&self, folder: &Path) -> io::Result<()>;
    /// How many bytes this person can still write there, where the system says it.
    fn room(&self, path: &Path) -> Option<u64>;
    /// Which file a program has open, so that `path` could not be moved or removed: `path` itself, or one in the
    /// folder it is. Some systems let no open file go.
    fn held(&self, path: &Path) -> Option<PathBuf>;
    /// Whether another program has this file open, as far as the system says it. Whoever has may still write into it
    /// after it was moved, and what they write goes with it where it is removed.
    fn in_use(&self, path: &Path) -> bool;
}
