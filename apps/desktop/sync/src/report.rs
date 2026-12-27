//! What the engine tells the person: how things stand, what did not go and what can be done about it, and what it
//! asks. No text for people is here; the interface says it in their language.

use crate::{remote::Id, tree::Inner};
use serde::{Deserialize, Serialize};

/// Why an entry is not the same on both sides.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Why {
    // It is in Drive alone, and that is how it is.
    /// It opens only in a browser that was approved for it.
    Protected,
    /// Its settings let the person read it and take no copy.
    NoCopies,
    /// Its name in Drive is one that this computer uses for temporary files.
    TemporaryName,
    /// Nobody has put any bytes into it yet.
    NotThereYet,
    /// One of the person's own rules keeps it out, on the side it is on.
    Ignored,

    // It is on this computer alone.
    /// It is in the synced folder and in none of the folders that are kept in step.
    OutsidePlaces,
    /// The person may not put anything into that folder of Drive.
    NoRightToAdd,
    /// A symbolic link, a device, a folder of another disk.
    NoFile,
    /// A copy of the link to a document. The document itself is copied in Drive.
    CopyOfLink,
    /// A copy of what only stands for a file whose bytes are in Drive. It holds nothing of the file. To have the file
    /// twice, the person copies it in Drive, or opens it here first.
    CopyOfStandIn,
    /// A program gave a synced file the name of a temporary one, and it is still called so.
    Renamed,
    /// Its name is no text that could be a name in Drive.
    NoName,
    /// Drive has a folder of this name there, which the person does not want on this computer.
    LeftOut,
    /// It is larger than the workspace takes, which is this many bytes.
    TooLarge(Option<u64>),
    /// The folder of Drive it is in is gone, or no longer shared.
    PlaceGone,
    /// It was changed here and became protected in Drive.
    ChangedAndProtected,

    // It waits, and goes on by itself.
    /// The entry in Drive is locked, as while it waits for approval.
    Locked,
    /// Another program has it open.
    InUse,
    /// The connection broke while its bytes were on their way.
    Interrupted,
    /// Drive has no room for it.
    StorageFull,
    /// This computer has no room for it.
    DiskFull,
    /// The system does not let the client read or write it.
    Denied,
    /// The system uses its name in Drive for something else in the folder, without showing it.
    NameTaken,
    /// Its path is longer than the system takes.
    TooLong,
    /// The workspace refused it, in its own words.
    Refused(String),
    /// The system refused it, in its own words.
    System(String),
}

/// What a person does about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    /// Work is on this computer alone, or something does not go on without the person.
    Attention,
    /// It is tried again by itself.
    Waiting,
    /// It is so on purpose.
    Told,
}

impl Why {
    pub fn weight(&self) -> Weight {
        match self {
            Self::Protected
            | Self::NoCopies
            | Self::TemporaryName
            | Self::NotThereYet
            | Self::Ignored
            | Self::NoFile
            | Self::CopyOfLink
            | Self::CopyOfStandIn => Weight::Told,
            Self::Locked | Self::InUse | Self::Interrupted | Self::Renamed => Weight::Waiting,
            _ => Weight::Attention,
        }
    }
}

/// What only stood for a file or a document of Drive is gone from the folder, and is not in the system's bin: it was
/// taken somewhere else, or removed at once. Whoever takes a link to the desktop wants to remove nothing for others. So
/// Drive keeps it, the link is here again, and the person says whether Drive's goes too (`Sync::taken_out`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakenOut {
    pub id: Id,
    /// Its path in the synced folder.
    pub path: Inner,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    /// Its path in the synced folder, or where it would be.
    pub path: Inner,
    /// Its id in Drive, where it has one.
    pub id: Option<Id>,
    /// The path of what is on this computer of it, to be shown in the system's own window. None where nothing of it is
    /// here, so that it is shown in Drive. What is on this computer alone has this and no id.
    pub here: Option<Inner>,
    pub why: Why,
}

/// What the engine does not do without an answer. Nothing else moves until then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// Many files are gone from this computer. `Go` moves them to Drive's trash, `Back` brings them here again.
    ManyGoneHere { files: usize, some: Vec<Inner> },
    /// Where a folder or a file was is a link now, or another disk, which is not looked into. What was there may be as
    /// well as ever somewhere else. `Go` moves it to Drive's trash, `Back` brings it here again, beside the link.
    LinkHere { path: Inner, files: usize },
    /// Many files are gone from Drive. `Go` moves them to this computer's trash, `Back` keeps them as new files.
    ManyGoneThere { files: usize, some: Vec<Inner> },
    /// A folder that is kept here was removed from the synced folder. `Go` stops keeping it, `Back` brings it here.
    PlaceGoneHere { id: Id, name: String },
    /// The synced folder is not there: it was removed or renamed, or its disk is not connected. `Back` makes it anew.
    /// There is no `Go`: the person connects the disk, says where it is, or stops syncing.
    FolderGone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Go,
    Back,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Looking at both sides for the first time since the start.
    #[default]
    Looking,
    Working,
    /// Both sides are the same, but for the troubles.
    Even,
    Paused,
    Offline,
    /// The session ended. What is not in Drive yet waits on this computer.
    SignedOut,
    Asking(Question),
    /// The client's own store cannot be written, which stops everything.
    Stuck(String),
    /// The engine met a fault of its own and does nothing until the person says to try again.
    Broken,
}

/// A file that both sides changed. Drive's version has the name, and the one from this computer stands beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    pub copy: Inner,
    pub of: Inner,
    /// The id of the entry in Drive that has the name.
    pub id: Option<Id>,
    pub at_ms: i64,
}
/// Which version of a conflict is to have the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    Mine,
    Theirs,
    Both,
}

/// A file whose bytes came or went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passed {
    pub at_ms: i64,
    pub path: Inner,
    pub up: bool,
    pub size: u64,
}

/// Bytes that still have to go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Left {
    pub up: u64,
    pub down: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moving {
    /// The entry in Drive. A new file from this computer has none yet.
    pub id: Option<Id>,
    pub name: String,
    pub up: bool,
    pub done: u64,
    pub size: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub state: State,
    /// Files on their way now.
    pub moving: Vec<Moving>,
    /// How many files still have to go one way or the other, those on their way included.
    pub waiting: usize,
    /// What of them is lined up, in bytes.
    pub left: Left,
    /// How many files both sides agree on.
    pub files: usize,
    pub troubles: Vec<Trouble>,
    pub conflicts: Vec<Conflict>,
    pub taken_out: Vec<TakenOut>,
    /// When a pause ends by itself.
    pub paused_until: Option<i64>,
}
