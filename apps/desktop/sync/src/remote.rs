//! Drive, as the engine needs it. `drive.rs` is the workspace; the tests have a stand-in that breaks where they say.

use crate::{nearby::Offer, nearby::Tickets, sums::Blocks};
use ows_client::api::Answer;
use std::{
    io::{self, Write},
    ops::Range,
};

/// The id of an entry in Drive.
pub type Id = String;
/// Where "My files" would stand among ids: the top of the person's own Drive has none.
pub const MINE: &str = "";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sort {
    Folder,
    /// Bytes someone uploaded.
    File,
    /// What an app of the workspace makes, by its kind. On the computer it is a link to it.
    Document(String),
}

/// Why an entry of Drive is not on the computer, whatever is done there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kept {
    /// It opens only in a browser that was approved for it (decision 0044).
    Protected,
    /// Its settings let this person read it and take no copy.
    NoCopies,
}

/// What the person may do with an entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rights {
    pub edit: bool,
    /// Put something new into this folder.
    pub add: bool,
    pub shift: bool,
    pub trash: bool,
    /// Nobody changes it until it is unlocked, as while it waits for approval.
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: Id,
    /// The folder it is in. `MINE` for the top of the person's own Drive, and none where that is not theirs to see.
    pub parent: Option<Id>,
    pub name: String,
    pub sort: Sort,
    /// Goes up with every change of the content, and with nothing else. A document's is always zero: its link stays.
    pub revision: i64,
    pub size: u64,
    pub modified_ms: i64,
    pub rights: Rights,
    pub kept_there: Option<Kept>,
    pub trashed: bool,
}

/// A file's bytes as they begin to arrive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arriving {
    /// The revision the bytes are at least of.
    pub revision: i64,
    pub length: Option<u64>,
    /// The hash of the whole version they are of. None from a workspace that does not say it with the bytes.
    pub sha256: Option<String>,
}

/// Bytes on their way to Drive. It is kept on the computer, so that a start goes on with it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Sending {
    pub upload: String,
    /// The file it makes, or whose bytes it replaces.
    pub file: Id,
    pub size: u64,
    pub offset: u64,
    /// A part that is not the last is a multiple of this.
    pub part: u64,
    /// Where the last part begins. Until it is sent, nothing in Drive has changed.
    pub last: u64,
    pub finished: bool,
    /// The version that the last part may replace. Drive refuses it where someone saved another one.
    #[serde(default)]
    pub expects: Option<i64>,
}

/// Where bytes go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum To {
    New { folder: Id, name: String },
    File(Id),
}

/// Hears how many bytes went and says whether to go on.
pub type GoOn<'a> = &'a mut dyn FnMut(u64) -> bool;

pub trait Remote: Send + Sync {
    /// The workspace's address, for links.
    fn address(&self) -> String;
    /// How large the blocks are by which a changed file is compared with its last version: what Dropbox takes.
    fn block(&self) -> u64 {
        4 * 1024 * 1024
    }
    /// Every entry the person can see, those in Trash included.
    fn list(&self) -> Answer<Vec<Entry>>;
    fn one(&self, id: &str) -> Answer<Option<Entry>>;
    /// The SHA-256 of a revision's bytes, where Drive knows it.
    fn hash(&self, id: &str, revision: i64) -> Answer<Option<String>>;
    /// The revision whose bytes have this hash, the newest first.
    fn revision_of(&self, id: &str, sha256: &str) -> Answer<Option<i64>>;
    /// Whether the version right before `revision` is `seen`: false where someone's version was replaced unseen.
    fn follows(&self, id: &str, revision: i64, seen: i64) -> Answer<bool>;
    /// Writes the bytes from `from` on. `begin` hears first what arrives and says whether to take it. Answers false
    /// where it was not taken, or `go_on` ended it.
    fn fetch(
        &self,
        id: &str,
        from: u64,
        begin: &mut dyn FnMut(Arriving) -> bool,
        out: &mut dyn Write,
        go_on: GoOn,
    ) -> Answer<bool>;
    /// Writes the bytes of a part of the file, exactly those of `range` (the first byte and the one behind the last)
    /// and exactly of the version `revision`, in one request. `go_on` hears how many of them came and may take its
    /// time.
    ///
    /// - `Ok(true)`: all of them are written.
    /// - `Ok(false)`: not all of them. Drive has another version by now or none, `range` ends behind the file, `out`
    ///   took no more, or `go_on` said to stop. Of another version nothing is written. The caller looks at the entry
    ///   again (`one`), and what is written already stays good for this version.
    /// - `Err`: the way broke. What was written before is good, and the caller goes on behind it.
    ///
    /// The bytes are as Drive sent them and are compared with nothing here. With the `blocks` of the version, or the
    /// `hash` of the whole, whoever keeps them does that before they are used.
    fn part(
        &self,
        id: &str,
        revision: i64,
        range: Range<u64>,
        out: &mut dyn Write,
        go_on: GoOn,
    ) -> Answer<bool> {
        // Whoever has nothing better takes the file from there and stops in between.
        let much = range.end.saturating_sub(range.start);
        let mut out = Upto { out, left: much };
        let mut begin = |arriving: Arriving| {
            arriving.revision == revision
                && arriving.length.is_none_or(|length| length >= range.end)
        };
        let mut heard = |had: u64| go_on(had.min(range.end) - range.start) && had < range.end;
        let whole = self.fetch(id, range.start, &mut begin, &mut out, &mut heard);
        if out.left == 0 {
            return Ok(true);
        }
        whole.map(|_| false)
    }
    /// The blocks of exactly this version, `block()` long, by which a file is put together from what is here and what
    /// is new, and each block is compared before it is kept. None where Drive has another version by now, where the
    /// workspace is older than this, or where it does not know them yet: the file is then taken whole.
    fn blocks(&self, id: &str, revision: i64) -> Answer<Option<Blocks>> {
        let _ = (id, revision);
        Ok(None)
    }
    /// Whether the organization lets files come from computers nearby. False too where the workspace is older than this.
    fn nearby_allowed(&self) -> Answer<bool> {
        Ok(false)
    }
    /// Tells Drive that this computer, at this address of its network, gives files to others who may have them, and
    /// answers what it knows their tickets by. None where the workspace is older than this (`nearby.rs`).
    fn nearby_offer(&self, computer: &str, address: &str) -> Answer<Option<Offer>> {
        let _ = (computer, address);
        Ok(None)
    }
    /// It no longer does.
    fn nearby_leave(&self, computer: &str, address: &str) {
        let _ = (computer, address);
    }
    /// The computers nearby that may have this version of a file, each with a ticket for it. Refused where the person
    /// may not download the file, and with 412 where it has another version by now.
    fn nearby_ask(
        &self,
        id: &str,
        revision: i64,
        computer: &str,
        address: &str,
    ) -> Answer<Option<Tickets>> {
        let _ = (id, revision, computer, address);
        Ok(None)
    }
    fn send_begin(&self, to: &To, size: u64, sha256: &str) -> Answer<Sending>;
    fn send_again(&self, upload: &str) -> Answer<Sending>;
    /// Sends the bytes from `sending.offset` up to `until`. Answers false where `go_on` ended it.
    fn send(
        &self,
        sending: &mut Sending,
        from: &mut dyn crate::files::Source,
        until: u64,
        go_on: GoOn,
    ) -> Answer<bool>;
    /// Lets Drive take the next `much` bytes from the file's own version `revision`, where they begin at `from`.
    /// Answers false where it cannot do that, and refuses with 412 where the file has another version by now.
    fn send_same(&self, sending: &mut Sending, from: u64, much: u64, revision: i64)
    -> Answer<bool>;
    fn send_end(&self, upload: &str);
    fn make_folder(&self, folder: &str, name: &str) -> Answer<Entry>;
    fn shift(&self, id: &str, name: Option<&str>, folder: Option<&str>) -> Answer<Entry>;
    fn trash(&self, id: &str) -> Answer<()>;
}

/// Takes so many bytes and leaves out what comes after them.
struct Upto<'a> {
    out: &'a mut dyn Write,
    left: u64,
}
impl Write for Upto<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let much = bytes.len().min(self.left as usize);
        self.out.write_all(&bytes[..much])?;
        self.left -= much as u64;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}
