//! Files on their way, and files that are read to know what is in them. A job knows everything it needs, runs on any
//! thread, and changes neither the synced files nor what is kept about them: it answers an outcome, and the engine
//! decides what comes of it (`settle.rs`).

use crate::{
    files::{Files, Seen, Source},
    known::Going,
    link::{self, DocumentLink},
    names::HOLD,
    nearby::{Asking, Nearby},
    pace::Way,
    remote::{Entry, Id, Remote, Sending, To},
    report::{Moving, Why},
    sums::{Blocks, Piece, Sum, hex},
    tree::{Inner, on_disk, split},
};
use ows_client::CallError;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::{self, Read, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// This much stays free on the disk, so that filling the folder does not stop everything else on the computer.
pub(crate) const LEFT_FREE: u64 = 256 * 1024 * 1024;
/// What Drive is asked to take from its own version in one go.
const MOST_SAME: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    Examine {
        path: Inner,
        seen: Seen,
    },
    Take {
        entry: Entry,
        /// The name of the file in the folder where it waits.
        name: String,
        /// Bytes of this very revision may be there from before.
        go_on: bool,
        to: Inner,
        /// The file that is there now, whose bytes may be replaced or have to step aside.
        there: Option<There>,
        read_only: bool,
    },
    Give {
        /// The id of the entry, or the path of a new file.
        key: String,
        path: Inner,
        seen: Seen,
        /// The hash of the bytes, where the file was read already.
        sha256: Option<String>,
        /// The blocks of these bytes, and of the ones both agreed on, where they are known.
        ours: Option<Arc<Blocks>>,
        theirs: Option<Arc<Blocks>>,
        to: To,
        /// The revision both agreed on, for an entry that is there.
        agreed: Option<i64>,
        going: Option<Going>,
        /// `going` began a moment ago, and nothing was sent.
        begun: bool,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct There {
    pub seen: Seen,
    /// Only for bytes that both sides changed.
    pub meets: Option<Meets>,
}
/// The hashes of the bytes that are no news to this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meets {
    pub here: String,
    /// What both agreed on.
    pub agreed: Option<String>,
}

impl Job {
    pub fn key(&self) -> &str {
        match self {
            Self::Examine { path, .. } => path,
            Self::Take { entry, .. } => &entry.id,
            Self::Give { key, .. } => key,
        }
    }
    /// The entry in Drive that it is about, where there is one already.
    fn id(&self) -> Option<&Id> {
        match self {
            Self::Take { entry, .. } => Some(&entry.id),
            Self::Give { key, agreed, .. } => agreed.is_some().then_some(key),
            Self::Examine { .. } => None,
        }
    }
    fn meets(&self) -> Option<&Meets> {
        match self {
            Self::Take { there, .. } => there.as_ref()?.meets.as_ref(),
            _ => None,
        }
    }
    /// The hash of the bytes here that meet Drive's.
    pub fn here(&self) -> Option<&String> {
        Some(&self.meets()?.here)
    }
    /// Whether these are bytes that meet the ones here and are no news.
    pub fn is_ours(&self, sha256: &str) -> bool {
        self.meets()
            .is_some_and(|meets| meets.here == sha256 || meets.agreed.as_deref() == Some(sha256))
    }
    pub fn size(&self) -> u64 {
        match self {
            Self::Examine { seen, .. } | Self::Give { seen, .. } => seen.size,
            Self::Take { entry, .. } => entry.size,
        }
    }
    /// Whether it goes up or comes down. None for a file that is only read.
    pub fn way(&self) -> Option<bool> {
        match self {
            Self::Examine { .. } => None,
            Self::Take { .. } => Some(false),
            Self::Give { .. } => Some(true),
        }
    }
}

/// The hash of a file that was read, its blocks where they are worth keeping, and the file itself.
type Whole = (String, Option<Blocks>, Box<dyn Source>);

#[derive(Debug)]
pub enum Outcome {
    Examined {
        path: Inner,
        seen: Seen,
        sha256: String,
        blocks: Option<Blocks>,
    },
    /// The bytes wait in the folder for arriving files.
    Took {
        job: Job,
        revision: i64,
        sha256: String,
        blocks: Option<Blocks>,
    },
    /// Drive's bytes are already the ones here, or the ones both agreed on.
    Equal {
        job: Job,
        revision: i64,
        sha256: String,
    },
    Gave {
        job: Job,
        entry: Entry,
        revision: i64,
        sha256: String,
        blocks: Option<Blocks>,
        /// These bytes arrived before, and the file here has others by now.
        stale: bool,
        /// Someone else's version came in between and was replaced.
        replaced: bool,
    },
    /// An upload began. It is kept before any bytes go, so that a start after a break knows about it.
    Began {
        job: Job,
        going: Going,
        blocks: Option<Blocks>,
    },
    /// Something moved on in the meantime, here or in Drive. Both are looked at again.
    Overtaken {
        job: Job,
        /// The upload is over. Another one has to begin.
        over: bool,
    },
    Failed {
        job: Job,
        why: Failure,
    },
}
#[derive(Debug)]
pub enum Failure {
    Remote(CallError),
    Here(io::Error),
    Why(Why),
}
impl From<CallError> for Failure {
    fn from(error: CallError) -> Self {
        Self::Remote(error)
    }
}
impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Here(error)
    }
}

/// Whether those who carry may still change anything on the disk. One of them may wait for the network for longer than
/// anybody waits for it, and find another engine at the same files when it comes back.
#[derive(Clone, Default)]
pub struct Gate(Arc<RwLock<bool>>);
impl Gate {
    /// Lets nobody through any more. What somebody is changing at this moment is done when it returns.
    pub fn shut(&self) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = true;
    }
    fn is_shut(&self) -> bool {
        *self.0.read().unwrap_or_else(PoisonError::into_inner)
    }
    /// Does it, or answers nothing where the gate is shut. It is not shut in between.
    fn pass<T>(&self, change: impl FnOnce() -> T) -> Option<T> {
        let shut = self.0.read().unwrap_or_else(PoisonError::into_inner);
        (!*shut).then(change)
    }
}

/// The beginning of a file whose way here broke, as this program wrote it: which version, how much of it, and its hash
/// so far.
struct Begun {
    revision: i64,
    size: u64,
    hash: Sum,
    /// What the hash of the whole has to be, where some of it is from another start and only taken to be this version.
    wanted: Option<String>,
}

/// What the jobs share. Cheap to clone.
#[derive(Clone)]
pub struct Carrier {
    pub files: Arc<dyn Files>,
    pub remote: Arc<dyn Remote>,
    pub root: PathBuf,
    /// Set while nothing may move: jobs end at their next part.
    pub halted: Arc<AtomicBool>,
    pub gate: Gate,
    /// By the names of the files where they wait. With these a file goes on where it stood also where Drive says no
    /// hash of it; only a start of the program begins it anew.
    begun: Arc<Mutex<HashMap<String, Begun>>>,
    /// Versions whose blocks did not make the file that Drive says they do. They are taken whole.
    doubted: Arc<Mutex<HashSet<(String, i64)>>>,
    /// The way that all of them share, with the person's limits.
    pub pace: Arc<Way>,
    /// The computers of others in this network, where the person wants them.
    pub nearby: Nearby,
    pub moving: Arc<Mutex<BTreeMap<String, Moving>>>,
}

pub fn lock<T>(shared: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a job ends with, besides an outcome.
enum End {
    Overtaken,
    /// Overtaken, and the upload with it.
    Over,
    Failed(Failure),
}
impl<T: Into<Failure>> From<T> for End {
    fn from(error: T) -> Self {
        Self::Failed(error.into())
    }
}

impl Carrier {
    pub fn new(files: Arc<dyn Files>, remote: Arc<dyn Remote>, root: PathBuf) -> Self {
        let (halted, pace): (Arc<AtomicBool>, Arc<Way>) = Default::default();
        Self {
            nearby: Nearby::new(files.clone(), remote.clone(), pace.clone(), halted.clone()),
            files,
            remote,
            root,
            halted,
            gate: Gate::default(),
            begun: Arc::default(),
            doubted: Arc::default(),
            pace,
            moving: Arc::default(),
        }
    }

    pub fn hold(&self, name: &str) -> PathBuf {
        self.root.join(HOLD).join(name)
    }

    pub fn run(&self, job: Job) -> Outcome {
        if !matches!(job, Job::Examine { .. }) {
            let name = match &job {
                Job::Take { to, .. } => split(to).1,
                Job::Give { path, .. } | Job::Examine { path, .. } => split(path).1,
            };
            let moving = Moving {
                id: job.id().cloned(),
                name: name.to_owned(),
                up: matches!(job, Job::Give { .. }),
                done: 0,
                size: job.size(),
            };
            lock(&self.moving).insert(job.key().to_owned(), moving);
        }
        let end = match &job {
            _ if self.is_over() => Err(End::Overtaken),
            Job::Examine { path, seen } => self.examine(path, seen),
            Job::Take { .. } => self.take(&job),
            Job::Give { .. } => self.give(&job),
        };
        lock(&self.moving).remove(job.key());
        match end {
            Ok(outcome) => outcome,
            Err(End::Overtaken) => Outcome::Overtaken { job, over: false },
            Err(End::Over) => Outcome::Overtaken { job, over: true },
            Err(End::Failed(why)) => Outcome::Failed { job, why },
        }
    }

    /// This much of a file is where it goes, and `went` bytes went for it since the last time.
    fn going_on(&self, key: &str, up: bool, done: u64, went: u64) -> bool {
        if let Some(moving) = lock(&self.moving).get_mut(key) {
            moving.done = done;
        }
        self.pace.pass(up, went, || self.is_over());
        !self.is_over()
    }
    /// How large the blocks of a file are that is worth looking at by blocks.
    fn blocks_of(&self, size: u64) -> Option<u64> {
        let block = self.remote.block();
        (size >= block * 2).then_some(block)
    }
    fn is_over(&self) -> bool {
        self.halted.load(Ordering::Relaxed) || self.gate.is_shut()
    }
    /// Changes something where files wait.
    fn change<T>(&self, change: impl FnOnce(&dyn Files) -> io::Result<T>) -> Result<T, End> {
        let changed = self.gate.pass(|| change(self.files.as_ref()));
        Ok(changed.ok_or(End::Overtaken)??)
    }

    /// Reads a file and answers its hash and its blocks, if it is the same file from the first byte to the last.
    fn read(&self, path: &Inner, seen: &Seen) -> Result<Whole, End> {
        let on_disk = on_disk(&self.root, path);
        if self.files.look(&on_disk)? != *seen {
            return Err(End::Overtaken);
        }
        let mut file = self.files.read(&on_disk)?;
        let (mut hash, mut size) = (Sum::new(self.blocks_of(seen.size)), 0);
        let mut part = vec![0u8; 256 * 1024];
        loop {
            let read = file.read(&mut part)?;
            if read == 0 {
                break;
            }
            if self.is_over() {
                return Err(End::Overtaken);
            }
            size += read as u64;
            hash.add(&part[..read]);
        }
        if size != seen.size || self.files.look(&on_disk)? != *seen {
            return Err(End::Overtaken);
        }
        let (sha256, blocks) = hash.end();
        Ok((sha256, blocks, file))
    }

    fn examine(&self, path: &Inner, seen: &Seen) -> Result<Outcome, End> {
        let (sha256, blocks, _) = self.read(path, seen)?;
        Ok(Outcome::Examined {
            path: path.clone(),
            seen: *seen,
            sha256,
            blocks,
        })
    }

    fn take(&self, job: &Job) -> Result<Outcome, End> {
        let Job::Take {
            entry,
            name,
            go_on,
            to,
            there,
            read_only,
        } = job
        else {
            unreachable!("only for what is taken")
        };
        if job.meets().is_some()
            && let Some(hash) = self.remote.hash(&entry.id, entry.revision)?
            && job.is_ours(&hash)
        {
            return Ok(Outcome::Equal {
                job: job.clone(),
                revision: entry.revision,
                sha256: hash,
            });
        }
        let waits = self.hold(name);
        let mut parts = self.parts(entry, to, there.as_ref())?;
        let theirs = parts.as_ref().map(|parts| parts.theirs.sha256.clone());
        // Bytes that another start of the program left are only good together with a hash that says so.
        let mut wanted = theirs.clone();
        let (mut from, mut hash) = (0, Sum::new(self.blocks_of(entry.size)));
        let begun = lock(&self.begun).remove(name);
        if let Ok(before) = self.files.look(&waits) {
            let begun =
                begun.filter(|begun| (begun.revision, begun.size) == (entry.revision, before.size));
            if let Some(begun) = begun.filter(|_| *go_on) {
                (from, hash, wanted) = (begun.size, begun.hash, begun.wanted.or(wanted));
            } else {
                let is_beginning = *go_on && before.size > 0 && before.size <= entry.size;
                if is_beginning && wanted.is_none() {
                    wanted = self.remote.hash(&entry.id, entry.revision)?;
                }
                if is_beginning && wanted.is_some() {
                    let mut file = self.files.read(&waits)?;
                    from = io::copy(&mut file, &mut hash)?;
                } else {
                    self.change(|files| files.remove(&waits))?;
                }
            }
        }
        if let Some(room) = self.files.room(&self.root)
            && room < (entry.size - from.min(entry.size)).saturating_add(LEFT_FREE)
        {
            return Err(Failure::Why(Why::DiskFull).into());
        }
        let mut out = Arrival {
            file: self.change(|files| files.write(&waits, from > 0))?,
            gate: &self.gate,
            size: from,
            hash,
            fault: None,
        };
        let mut revision = entry.revision;
        let mut arrives = None;
        // Where all of it was there already, nothing more is asked for.
        if from < entry.size || from == 0 {
            let mut begin = |arriving: crate::remote::Arriving| {
                // Bytes of two versions do not make a file.
                let fits = from == 0 || arriving.revision == entry.revision;
                arrives = Some(arriving.revision);
                revision = arriving.revision.max(entry.revision);
                // Drive's versions have no hash of a file that nobody changed since it was made. With the bytes it
                // says the hash of what they are.
                if arriving.sha256.is_some() {
                    wanted = arriving.sha256;
                }
                fits
            };
            let mut had = from;
            let mut heard = |done: u64| {
                let went = done.saturating_sub(had);
                had = done;
                self.going_on(&entry.id, false, done, went)
            };
            heard(from);
            let whole = match &mut parts {
                Some(parts) => {
                    arrives = Some(entry.revision);
                    self.put_together(entry, parts, &mut out)
                }
                None => self
                    .remote
                    .fetch(&entry.id, from, &mut begin, &mut out, &mut heard),
            };
            if let Some(fault) = out.fault.take() {
                return Err(fault.into());
            }
            let over = self.is_over();
            if (whole.is_err() || over)
                && out.size > 0
                && let Some(revision) = arrives
            {
                // What came stays for the next time.
                let begun = Begun {
                    revision,
                    size: out.size,
                    hash: out.hash.clone(),
                    wanted: wanted.clone(),
                };
                let kept = || lock(&self.begun).insert(name.clone(), begun);
                self.gate.pass(kept);
            }
            if !whole? {
                if over {
                    return Err(End::Overtaken);
                }
                drop(out);
                let empty = self.files.look(&waits).is_ok_and(|seen| seen.size == 0);
                self.change(|files| files.remove(&waits))?;
                return Err(if from == 0 && empty {
                    Failure::Why(Why::NotThereYet).into()
                } else {
                    End::Overtaken
                });
            }
        }
        self.change(|_| out.file.keep())?;
        let (sha256, blocks) = out.hash.end();
        drop(out.file);
        if wanted.is_some_and(|wanted| wanted != sha256) {
            self.change(|files| files.remove(&waits))?;
            if theirs.is_some() {
                lock(&self.doubted).insert((entry.id.clone(), entry.revision));
            }
            return Err(End::Overtaken);
        }
        let target = on_disk(&self.root, to);
        let like = there.as_ref().map(|_| target.as_path());
        self.change(|files| files.dress(&waits, entry.modified_ms, *read_only, like))?;
        Ok(Outcome::Took {
            job: job.clone(),
            revision,
            sha256,
            blocks,
        })
    }

    /// How a file is put together from what is here already and what others nearby have. None where neither helps and it
    /// is taken whole, as it is where Drive does not know its blocks.
    fn parts(
        &self,
        entry: &Entry,
        to: &Inner,
        there: Option<&There>,
    ) -> Result<Option<Parts>, End> {
        if lock(&self.doubted).contains(&(entry.id.clone(), entry.revision)) {
            return Ok(None);
        }
        let block = self.blocks_of(entry.size);
        // What only stands for the file has no block of it.
        let before = there.filter(|there| {
            !there.seen.away && block.is_some_and(|block| there.seen.size >= block)
        });
        let asking = self.nearby.ask(&entry.id, entry.revision, entry.size);
        let theirs = match (block, &asking) {
            (Some(_), None) if before.is_none() => return Ok(None),
            (Some(_), _) => self.remote.blocks(&entry.id, entry.revision)?,
            (None, asking) => asking.as_ref().map(Asking::whole),
        };
        let Some(theirs) = theirs.filter(|theirs| theirs.size == entry.size) else {
            return Ok(None);
        };
        // A file that cannot be read, or is written in at the moment, is no help and no harm.
        let here = before.and_then(|there| self.read(to, &there.seen).ok());
        let (pieces, here) = match here {
            Some((_, Some(ours), file)) => (theirs.down(&ours), Some(file)),
            _ => {
                let all = Piece {
                    at: 0..theirs.size,
                    same: None,
                };
                (vec![all], None)
            }
        };
        Ok(Some(Parts {
            theirs,
            pieces,
            here,
            asking,
        }))
    }

    /// Goes on with a file up to its end: what is here from here, and the rest from a computer nearby or from Drive.
    /// What comes from anywhere but Drive is compared before it is written, block by block. Answers as `Remote::part`
    /// does.
    fn put_together(
        &self,
        entry: &Entry,
        parts: &mut Parts,
        out: &mut Arrival,
    ) -> Result<bool, CallError> {
        let theirs = &parts.theirs;
        let went = |done, went| self.going_on(&entry.id, false, done, went);
        for piece in &parts.pieces {
            while out.size < piece.at.end {
                let from = out.size;
                let block = from - from % theirs.block + theirs.block;
                let part = from..block.min(piece.at.end);
                let same = piece.same.map(|same| same + (from - piece.at.start));
                let found = same
                    .zip(parts.here.as_mut())
                    .and_then(|(at, here)| read_at(here.as_mut(), at, part.end - from))
                    .filter(|bytes| out.hash.goes_on(bytes, theirs));
                if let Some(bytes) = found {
                    if out.write_all(&bytes).is_err() || !went(part.end, 0) {
                        return Ok(false);
                    }
                    continue;
                }
                let mut near = None;
                while let Some(asking) = parts.asking.as_mut() {
                    near = asking.bytes(&part);
                    match &near {
                        // From here on it is Drive's.
                        None => parts.asking = None,
                        Some(bytes) if out.hash.goes_on(bytes, theirs) => break,
                        Some(_) => asking.wrong(),
                    }
                    if self.is_over() {
                        return Ok(false);
                    }
                }
                if let Some(bytes) = near {
                    if out.write_all(&bytes).is_err() || !went(part.end, part.end - from) {
                        return Ok(false);
                    }
                    continue;
                }
                // All that is new in one go, but where a block that seemed to be here is not.
                let end = if same.is_some() {
                    part.end
                } else {
                    piece.at.end
                };
                let mut had = 0;
                let heard = &mut |has: u64| {
                    let new = has.saturating_sub(had);
                    had = has;
                    went(from + has, new)
                };
                let (id, revision) = (&entry.id, entry.revision);
                if !self.remote.part(id, revision, from..end, out, heard)? {
                    return Ok(false);
                }
            }
        }
        Ok(out.size == theirs.size)
    }

    /// An upload that began before, where it still leads somewhere. One that arrived did so with the bytes this file
    /// had then, and it gets the ones it has now next. Any other goes on where it has the same bytes and the same
    /// goal, and nobody else was at that.
    fn sent_before(
        &self,
        going: &Going,
        aim: &str,
        sha256: &str,
        agreed: Option<i64>,
    ) -> Result<Option<Sending>, End> {
        let sending = match self.remote.send_again(&going.sending.upload) {
            Err(error @ (CallError::Offline | CallError::SignedOut)) => return Err(error.into()),
            Err(_) => None,
            Ok(sending) if sending.finished => return Ok(Some(sending)),
            Ok(sending) => Some(sending),
        };
        let still = self.is_still(&going.sending.file, agreed)?;
        if let Some(sending) = sending {
            if still && going.to == aim && going.sha256 == sha256 {
                return Ok(Some(sending));
            }
            self.remote.send_end(&sending.upload);
        }
        if still { Ok(None) } else { Err(End::Over) }
    }

    /// Whether an entry in Drive is the one both agreed on. A new file has none.
    fn is_still(&self, id: &str, agreed: Option<i64>) -> Result<bool, End> {
        let Some(agreed) = agreed else {
            return Ok(true);
        };
        let now = self.remote.one(id)?;
        Ok(now.is_some_and(|now| !now.trashed && now.revision == agreed))
    }

    /// Why a file is none of its own, where somebody copied what only stands for one under the name of a file:
    /// "Report.pdf.indrive" as "Budget.pdf". Its bytes would be Drive's from then on, for everybody.
    fn is_none(&self, path: &Inner, seen: &Seen) -> Result<Option<Why>, End> {
        let name = split(path).1;
        // One that says by its name that it is a link is looked at where the folder is planned.
        if seen.size > link::MOST || link::may_be(name, seen.size) {
            return Ok(None);
        }
        let on_disk = on_disk(&self.root, path);
        // Another one by now, which may be only in Drive: reading it would fetch it.
        if self.files.look(&on_disk)? != *seen {
            return Err(End::Overtaken);
        }
        let mut bytes = vec![];
        let file = self.files.read(&on_disk)?;
        file.take(link::MOST).read_to_end(&mut bytes)?;
        let link = DocumentLink::read(&bytes);
        Ok(link.map(|link| match link.is_of_file() {
            true => Why::CopyOfStandIn,
            false => Why::CopyOfLink,
        }))
    }

    fn give(&self, job: &Job) -> Result<Outcome, End> {
        let Job::Give {
            key,
            path,
            seen,
            sha256,
            ours,
            theirs,
            to,
            agreed,
            going,
            begun,
        } = job
        else {
            unreachable!("only for what is given")
        };
        if let Some(why) = self.is_none(path, seen)? {
            return Err(Failure::Why(why).into());
        }
        // What Drive has already is only found by the blocks of the bytes here.
        let known = sha256
            .as_ref()
            .filter(|_| ours.is_some() || theirs.is_none());
        let (sha256, blocks, mut file) = match known {
            Some(sha256) => {
                let on_disk = on_disk(&self.root, path);
                if self.files.look(&on_disk)? != *seen {
                    return Err(End::Overtaken);
                }
                (sha256.clone(), None, self.files.read(&on_disk)?)
            }
            None => self.read(path, seen)?,
        };
        let aim = aim(to);
        let sent = match going {
            Some(going) if *begun => Some(going.sending.clone()),
            Some(going) => self.sent_before(going, &aim, &sha256, *agreed)?,
            None => None,
        };
        let (Some(mut sending), Some(going)) = (sent, going) else {
            let going = Going {
                sending: self.remote.send_begin(to, seen.size, &sha256)?,
                to: aim,
                sha256: sha256.clone(),
                path: path.clone(),
                seen: *seen,
            };
            let mut job = job.clone();
            if let Job::Give {
                sha256: hash,
                ours,
                going: kept,
                begun,
                ..
            } = &mut job
            {
                (*hash, *begun) = (Some(sha256), true);
                *kept = Some(going.clone());
                if let Some(blocks) = &blocks {
                    *ours = Some(Arc::new(blocks.clone()));
                }
            }
            return Ok(Outcome::Began { job, going, blocks });
        };
        let stale = going.sha256 != sha256;
        let sha256 = going.sha256.clone();
        if !sending.finished {
            let last = sending.last;
            let ours = blocks.as_ref().or(ours.as_deref());
            let pieces = match (ours, theirs, agreed) {
                (Some(ours), Some(theirs), Some(_)) => ours.from(theirs, sending.part, last),
                _ => vec![],
            };
            for piece in pieces {
                if let (Some(from), Some(agreed)) = (piece.same, agreed)
                    && !self.same(key, &mut sending, from, &piece.at, *agreed)?
                {
                    // This Drive takes nothing from what it has: everything is sent.
                    break;
                }
                if !self.send(key, &mut sending, file.as_mut(), piece.at.end)? {
                    return Err(End::Overtaken);
                }
            }
            if !self.send(key, &mut sending, file.as_mut(), last)? {
                return Err(End::Overtaken);
            }
            // Drive is told with the last part which version it may replace. One that does not know how to compare
            // them takes the bytes over whatever is there, so this is the last moment to look at it from here.
            if !self.is_still(&sending.file, *agreed)? {
                self.remote.send_end(&sending.upload);
                return Err(End::Over);
            }
            sending.expects = *agreed;
            let size = sending.size;
            if !self.send(key, &mut sending, file.as_mut(), size)? {
                return Err(End::Overtaken);
            }
        }
        let Some(entry) = self.remote.one(&sending.file)? else {
            return Err(End::Over);
        };
        // The version these bytes are, which is not the newest where someone was at it right after.
        let revision = match self.remote.revision_of(&entry.id, &sha256)? {
            Some(revision) => revision,
            None => match self.remote.hash(&entry.id, entry.revision)? {
                // Drive keeps no versions of a file that is new.
                None => entry.revision,
                // Another's bytes are there. Zero is a revision nothing has, so they come here next.
                Some(_) => 0,
            },
        };
        let replaced = match agreed {
            Some(agreed) => !self.remote.follows(&entry.id, revision, *agreed)?,
            None => false,
        };
        Ok(Outcome::Gave {
            job: job.clone(),
            entry,
            revision,
            sha256,
            blocks,
            stale,
            replaced,
        })
    }

    /// Sends the bytes of a file up to `until`. Answers false where nobody goes on.
    fn send(
        &self,
        key: &str,
        sending: &mut Sending,
        file: &mut dyn Source,
        until: u64,
    ) -> Result<bool, End> {
        let mut had = sending.offset;
        let mut heard = |done: u64| {
            let went = done.saturating_sub(had);
            had = done;
            self.going_on(key, true, done, went)
        };
        let sent = self.remote.send(sending, file, until, &mut heard);
        sent.map_err(overtaken)
    }

    /// Lets Drive take bytes of a piece from the version it has, where `from` is where they begin in it. Answers false
    /// where it does not do that.
    fn same(
        &self,
        key: &str,
        sending: &mut Sending,
        from: u64,
        piece: &std::ops::Range<u64>,
        agreed: i64,
    ) -> Result<bool, End> {
        while piece.contains(&sending.offset) {
            let much = (piece.end - sending.offset).min(MOST_SAME.next_multiple_of(sending.part));
            let from = from + (sending.offset - piece.start);
            let taken = self.remote.send_same(sending, from, much, agreed);
            if !taken.map_err(overtaken)? {
                return Ok(false);
            }
            if !self.going_on(key, true, sending.offset, 0) {
                return Err(End::Overtaken);
            }
        }
        Ok(true)
    }
}

/// A file that is put together from several places.
struct Parts {
    /// Drive's blocks of the version that is wanted.
    theirs: Blocks,
    pieces: Vec<Piece>,
    /// The older version that is here.
    here: Option<Box<dyn Source>>,
    asking: Option<Asking>,
}
fn read_at(file: &mut dyn Source, at: u64, much: u64) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut bytes = vec![0; much as usize];
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

/// What a refused part means: someone saved another version in the meantime, or anything else.
fn overtaken(error: CallError) -> End {
    match error {
        CallError::Refused(refused)
            if refused.status == 412 && refused.detail["reason"] == "revision" =>
        {
            End::Over
        }
        error => error.into(),
    }
}

/// Where an upload goes, as it is kept (`Going::makes` reads it).
fn aim(to: &To) -> String {
    match to {
        To::File(id) => format!("file {id}"),
        To::New { folder, name } => format!("new {folder} {name}"),
    }
}

/// Writes what arrives, and keeps why that did not work: the one who fetches it only hears that it did not.
struct Arrival<'a> {
    file: Box<dyn crate::files::Sink>,
    gate: &'a Gate,
    /// How much is in the file, and its hash.
    size: u64,
    hash: Sum,
    fault: Option<io::Error>,
}
impl Write for Arrival<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let Some(written) = self.gate.pass(|| self.file.write(bytes)) else {
            return Err(io::Error::other("nobody waits for it any more"));
        };
        match written {
            Ok(written) => {
                self.size += written as u64;
                self.hash.add(&bytes[..written]);
                Ok(written)
            }
            Err(error) => {
                let kind = error.kind();
                self.fault = Some(error);
                Err(kind.into())
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// The hash of bytes in memory, or of a file, however large.
pub fn sha256_of(bytes: &[u8]) -> String {
    hex(Sha256::new_with_prefix(bytes))
}
pub fn sha256_at(files: &dyn Files, path: &Path) -> io::Result<String> {
    let mut sum = Sum::new(None);
    io::copy(&mut files.read(path)?, &mut sum)?;
    Ok(sum.end().0)
}
