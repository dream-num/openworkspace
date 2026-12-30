//! A Drive in memory with several people in it, which breaks before or after it did what it was asked.

use super::{Fuse, judge::Judge};
use crate::{
    carry::sha256_of,
    files::Source,
    nearby::{Offer, Tickets},
    remote::{Arriving, Entry, GoOn, Id, Kept, MINE, Remote, Rights, Sending, Sort, To},
    sums::{Blocks, Sum},
};
use ows_client::api::{Answer, CallError, Refused};
use std::{
    collections::BTreeMap,
    io::Write,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Clone, Debug)]
pub struct Version {
    pub revision: i64,
    pub bytes: Arc<Vec<u8>>,
}
#[derive(Clone, Debug)]
pub struct Item {
    pub parent: Id,
    pub name: String,
    pub sort: Sort,
    pub versions: Vec<Version>,
    pub rights: Rights,
    pub kept_there: Option<Kept>,
    pub trashed: bool,
    /// The person can no longer see it.
    pub hidden: bool,
}
struct Upload {
    to: To,
    size: u64,
    sha256: String,
    bytes: Vec<u8>,
    file: Id,
    finished: bool,
}

/// How the next calls go wrong.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub offline: bool,
    pub signed_out: bool,
    /// Of a hundred calls, this many get no answer: half of them before anything was done, half after.
    pub lost: u32,
    /// A file that was never changed has no version with a hash, as in Drive.
    pub no_first_hash: bool,
    pub largest: Option<u64>,
    /// The size of a part of an upload.
    pub part: u64,
    /// The size of a file's blocks, and of the pieces in which it comes.
    pub block: u64,
    /// A workspace from before a changed file could send its new blocks alone, or name the version it replaces, and
    /// before it said which blocks a file has and what the hash of the bytes is that it gives.
    pub is_old: bool,
    /// One byte of what it gives is another one.
    pub spoils: Option<u64>,
}
/// Whether the way breaks at a step.
pub type Breaks = Box<dyn FnMut(&str) -> bool + Send>;

pub struct Cloud {
    pub fuse: Arc<Fuse>,
    items: Mutex<BTreeMap<Id, Item>>,
    uploads: Mutex<BTreeMap<String, Upload>>,
    count: Mutex<i64>,
    pub options: Mutex<Options>,
    random: Mutex<fastrand::Rng>,
    /// What changed, as the live channel would say it.
    news: Mutex<Vec<Id>>,
    /// How many bytes were sent, and how many Drive took from what it had.
    pub sent: AtomicU64,
    pub taken: AtomicU64,
    /// How many bytes it gave.
    pub given: AtomicU64,
    pub judge: Judge,
    breaks: Mutex<Option<Breaks>>,
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

pub const ALL: Rights = Rights {
    edit: true,
    add: true,
    shift: true,
    trash: true,
    locked: false,
};

fn refused(status: u16, reason: &str) -> CallError {
    CallError::Refused(Box::new(Refused {
        status,
        message: format!("refused: {reason}"),
        detail: serde_json::json!({ "reason": reason }),
        ..Default::default()
    }))
}

impl Cloud {
    pub fn new(fuse: Arc<Fuse>, seed: u64) -> Self {
        Self {
            fuse,
            items: Mutex::default(),
            uploads: Mutex::default(),
            count: Mutex::new(100),
            options: Mutex::new(Options {
                part: 4,
                block: 4,
                ..Default::default()
            }),
            random: Mutex::new(fastrand::Rng::with_seed(seed)),
            news: Mutex::default(),
            sent: AtomicU64::new(0),
            taken: AtomicU64::new(0),
            given: AtomicU64::new(0),
            judge: Judge::default(),
            breaks: Mutex::default(),
        }
    }
    fn next(&self) -> i64 {
        let mut count = lock(&self.count);
        *count += 1;
        *count
    }

    // What others do, or the person in a browser.

    pub fn add(&self, parent: &str, name: &str, sort: Sort) -> Id {
        let id = format!("id{}", self.next());
        let item = Item {
            parent: parent.into(),
            name: name.into(),
            sort,
            versions: vec![],
            rights: ALL,
            kept_there: None,
            trashed: false,
            hidden: false,
        };
        lock(&self.items).insert(id.clone(), item);
        lock(&self.news).push(id.clone());
        id
    }
    pub fn folder(&self, parent: &str, name: &str) -> Id {
        self.add(parent, name, Sort::Folder)
    }
    pub fn file(&self, parent: &str, name: &str, bytes: &[u8]) -> Id {
        let id = self.add(parent, name, Sort::File);
        self.save(&id, bytes);
        id
    }
    pub fn save(&self, id: &str, bytes: &[u8]) {
        let revision = self.next();
        self.change(id, |item| {
            item.versions.push(Version {
                revision,
                bytes: Arc::new(bytes.to_vec()),
            });
        });
    }
    pub fn change(&self, id: &str, change: impl FnOnce(&mut Item)) {
        if let Some(item) = lock(&self.items).get_mut(id) {
            change(item);
        }
        lock(&self.news).push(id.to_owned());
    }
    pub fn items(&self) -> BTreeMap<Id, Item> {
        lock(&self.items).clone()
    }
    pub fn bytes(&self, id: &str) -> Option<Vec<u8>> {
        let items = lock(&self.items);
        Some(items.get(id)?.versions.last()?.bytes.to_vec())
    }
    pub fn news(&self) -> Vec<Id> {
        std::mem::take(&mut *lock(&self.news))
    }
    /// Whether an entry, or a folder it is in, is in Trash or out of sight.
    pub fn is_gone(&self, id: &str) -> bool {
        let items = lock(&self.items);
        gone(&items, id)
    }

    pub fn breaks(&self, at: Option<Breaks>) {
        *lock(&self.breaks) = at;
    }
    fn call<T>(&self, name: &str, act: impl FnOnce() -> Answer<T>) -> Answer<T> {
        self.fuse.pause(name);
        if lock(&self.breaks)
            .as_mut()
            .is_some_and(|breaks| breaks(name))
        {
            return Err(CallError::Offline);
        }
        if !self.fuse.burn() {
            return Err(CallError::Offline);
        }
        let options = lock(&self.options).clone();
        if options.offline {
            return Err(CallError::Offline);
        }
        if options.signed_out {
            return Err(CallError::SignedOut);
        }
        let luck = lock(&self.random).u32(0..200);
        if luck < options.lost {
            return Err(CallError::Offline);
        }
        let answer = act();
        if luck < options.lost * 2 || !self.fuse.burn() {
            return Err(CallError::Offline);
        }
        answer
    }

    fn entry(&self, items: &BTreeMap<Id, Item>, id: &str) -> Option<Entry> {
        let item = items.get(id).filter(|item| !item.hidden)?;
        let last = item.versions.last();
        let parent = items.get(&item.parent);
        let seen = item.parent == MINE || parent.is_some_and(|parent| !parent.hidden);
        Some(Entry {
            id: id.into(),
            parent: seen.then(|| item.parent.clone()),
            name: item.name.clone(),
            sort: item.sort.clone(),
            revision: match item.sort {
                Sort::File => last.map_or(1, |version| version.revision),
                _ => 0,
            },
            size: last.map_or(0, |version| version.bytes.len() as u64),
            modified_ms: last.map_or(1, |version| version.revision),
            rights: item.rights,
            kept_there: item.kept_there,
            trashed: item.trashed,
        })
    }

    fn may(&self, id: &str, may: impl Fn(&Rights) -> bool) -> Answer<()> {
        let items = lock(&self.items);
        if id == MINE {
            return Ok(());
        }
        let item = items.get(id).filter(|_| !gone(&items, id));
        let item = item.ok_or_else(|| refused(404, "not_found"))?;
        if item.rights.locked {
            return Err(refused(423, "locked"));
        }
        if !may(&item.rights) {
            return Err(refused(403, "forbidden"));
        }
        Ok(())
    }

    fn arrive(&self, upload: &mut Upload, expects: Option<i64>) -> Answer<()> {
        if sha256_of(&upload.bytes) != upload.sha256 {
            return Err(refused(400, "hash"));
        }
        if let (To::File(id), Some(expects)) = (&upload.to, expects)
            && !lock(&self.options).is_old
            && self.revision(id) != Some(expects)
        {
            return Err(refused(412, "revision"));
        }
        match upload.to.clone() {
            To::File(id) => {
                self.may(&id, |rights| rights.edit)?;
                self.save(&id, &upload.bytes);
            }
            To::New { folder, name } => {
                self.may(&folder, |rights| rights.add)?;
                let id = upload.file.clone();
                let made = self.add(&folder, &name, Sort::File);
                let item = lock(&self.items).remove(&made).expect("just made");
                lock(&self.items).insert(id.clone(), item);
                self.save(&id, &upload.bytes);
            }
        }
        upload.finished = true;
        Ok(())
    }
    fn revision(&self, id: &str) -> Option<i64> {
        let items = lock(&self.items);
        Some(self.entry(&items, id)?.revision)
    }
    fn sending(&self, id: &str, upload: &Upload) -> Sending {
        let part = lock(&self.options).part.max(1);
        let last = upload.size.saturating_sub(1) / part * part;
        Sending {
            upload: id.into(),
            file: upload.file.clone(),
            size: upload.size,
            offset: upload.bytes.len() as u64,
            part,
            last,
            finished: upload.finished,
            expects: None,
        }
    }
}

fn gone(items: &BTreeMap<Id, Item>, id: &str) -> bool {
    let mut at = items.get(id);
    if at.is_none() {
        return true;
    }
    while let Some(item) = at {
        if item.trashed || item.hidden {
            return true;
        }
        at = items.get(&item.parent);
    }
    // The top, or a folder of somebody else's that nobody sees here.
    false
}

impl Remote for Cloud {
    fn address(&self) -> String {
        "https://workspace.test".into()
    }
    fn block(&self) -> u64 {
        lock(&self.options).block
    }
    fn list(&self) -> Answer<Vec<Entry>> {
        self.call("list", || {
            let items = lock(&self.items);
            Ok(items
                .keys()
                .filter_map(|id| self.entry(&items, id))
                .collect())
        })
    }
    fn one(&self, id: &str) -> Answer<Option<Entry>> {
        self.call("one", || Ok(self.entry(&lock(&self.items), id)))
    }
    fn hash(&self, id: &str, revision: i64) -> Answer<Option<String>> {
        self.call("hash", || {
            let items = lock(&self.items);
            let Some(item) = items.get(id) else {
                return Err(refused(404, "not_found"));
            };
            let first = lock(&self.options).no_first_hash && item.versions.len() == 1;
            let versions = item.versions.iter().filter(|_| !first);
            Ok(versions
                .filter(|version| version.revision == revision)
                .map(|version| sha256_of(&version.bytes))
                .next())
        })
    }
    fn revision_of(&self, id: &str, sha256: &str) -> Answer<Option<i64>> {
        self.call("revision_of", || {
            let items = lock(&self.items);
            let Some(item) = items.get(id) else {
                return Err(refused(404, "not_found"));
            };
            let first = lock(&self.options).no_first_hash && item.versions.len() == 1;
            let mut versions = item.versions.iter().rev().filter(|_| !first);
            Ok(versions
                .find(|version| sha256_of(&version.bytes) == sha256)
                .map(|version| version.revision))
        })
    }
    fn follows(&self, id: &str, revision: i64, seen: i64) -> Answer<bool> {
        self.call("follows", || {
            let items = lock(&self.items);
            let Some(item) = items.get(id) else {
                return Ok(true);
            };
            let before = item.versions.iter().rev();
            let mut before = before.filter(|version| version.revision < revision);
            Ok(before.next().is_none_or(|version| version.revision <= seen))
        })
    }
    fn fetch(
        &self,
        id: &str,
        from: u64,
        begin: &mut dyn FnMut(Arriving) -> bool,
        out: &mut dyn Write,
        go_on: GoOn,
    ) -> Answer<bool> {
        let version = self.call("fetch", || {
            self.may(id, |_| true).or_else(|error| match error {
                CallError::Refused(refused) if refused.status == 423 => Ok(()),
                error => Err(error),
            })?;
            Ok(lock(&self.items)[id].versions.last().cloned())
        })?;
        let Some(version) = version else {
            return Ok(false);
        };
        let arriving = Arriving {
            revision: version.revision,
            length: Some(version.bytes.len() as u64),
            sha256: (!lock(&self.options).is_old).then(|| sha256_of(&version.bytes)),
        };
        if from > version.bytes.len() as u64 || !begin(arriving) {
            return Ok(false);
        }
        let mut had = from;
        for part in version.bytes[from as usize..].chunks(self.block() as usize) {
            self.call("part", || Ok(()))?;
            self.given.fetch_add(part.len() as u64, Ordering::Relaxed);
            let mut part = part.to_vec();
            let spoilt = lock(&self.options)
                .spoils
                .and_then(|at| at.checked_sub(had));
            if let Some(byte) = spoilt.and_then(|at| part.get_mut(at as usize)) {
                *byte ^= 1;
            }
            if out.write_all(&part).is_err() {
                return Ok(false);
            }
            had += part.len() as u64;
            if !go_on(had) {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn blocks(&self, id: &str, revision: i64) -> Answer<Option<Blocks>> {
        let bytes = self.call("blocks", || {
            if lock(&self.options).is_old {
                return Ok(None);
            }
            self.may(id, |_| true)?;
            let version = lock(&self.items)[id].versions.last().cloned();
            Ok(version.filter(|version| version.revision == revision))
        })?;
        Ok(bytes.and_then(|version| {
            let mut sum = Sum::new(Some(self.block()));
            sum.add(&version.bytes);
            sum.end().1
        }))
    }
    fn nearby_allowed(&self) -> Answer<bool> {
        self.call("allowed", || Ok(lock(&self.judge.rules).allowed))
    }
    fn nearby_offer(&self, computer: &str, address: &str) -> Answer<Option<Offer>> {
        self.call("offer", || Ok(self.judge.offer(computer, address)))
    }
    fn nearby_leave(&self, computer: &str, _: &str) {
        self.judge.leave(computer);
    }
    fn nearby_ask(
        &self,
        id: &str,
        revision: i64,
        computer: &str,
        _: &str,
    ) -> Answer<Option<Tickets>> {
        self.call("ask", || {
            self.may(id, |_| true)?;
            let version = lock(&self.items)[id].versions.last().cloned();
            let Some(version) = version.filter(|version| version.revision == revision) else {
                return Err(refused(412, "revision"));
            };
            let (size, sha256) = (version.bytes.len() as u64, sha256_of(&version.bytes));
            Ok(self.judge.ask((id, revision, size, &sha256), computer))
        })
    }
    fn send_begin(&self, to: &To, size: u64, sha256: &str) -> Answer<Sending> {
        self.call("send_begin", || {
            let largest = lock(&self.options).largest;
            if largest.is_some_and(|largest| size > largest) {
                return Err(refused(413, "too_large"));
            }
            let file = match to {
                To::File(id) => {
                    self.may(id, |rights| rights.edit)?;
                    id.clone()
                }
                To::New { folder, .. } => {
                    self.may(folder, |rights| rights.add)?;
                    format!("id{}", self.next())
                }
            };
            let id = format!("up{}", self.next());
            let upload = Upload {
                to: to.clone(),
                size,
                sha256: sha256.into(),
                bytes: vec![],
                file,
                finished: false,
            };
            let sending = self.sending(&id, &upload);
            lock(&self.uploads).insert(id, upload);
            Ok(sending)
        })
    }
    fn send_again(&self, id: &str) -> Answer<Sending> {
        self.call("send_again", || {
            let uploads = lock(&self.uploads);
            let upload = uploads.get(id);
            let upload = upload.ok_or_else(|| refused(404, "not_found"))?;
            Ok(self.sending(id, upload))
        })
    }
    fn send(
        &self,
        sending: &mut Sending,
        from: &mut dyn Source,
        until: u64,
        go_on: GoOn,
    ) -> Answer<bool> {
        from.seek(std::io::SeekFrom::Start(sending.offset))
            .map_err(|_| CallError::Offline)?;
        while sending.offset < until || (sending.size == 0 && !sending.finished) {
            let much = sending.part.min(sending.size - sending.offset) as usize;
            let mut part = vec![0; much];
            from.read_exact(&mut part).map_err(|_| CallError::Offline)?;
            let last = sending.offset + much as u64 == sending.size;
            let name = if last { "send_last" } else { "send" };
            let done = self.call(name, || {
                let mut uploads = lock(&self.uploads);
                let upload = uploads.get_mut(&sending.upload);
                let upload = upload.ok_or_else(|| refused(404, "not_found"))?;
                if upload.bytes.len() as u64 != sending.offset {
                    return Err(refused(409, "offset"));
                }
                upload.bytes.extend(&part);
                self.sent.fetch_add(part.len() as u64, Ordering::Relaxed);
                if upload.bytes.len() as u64 == upload.size
                    && let Err(error) = self.arrive(upload, sending.expects)
                {
                    uploads.remove(&sending.upload);
                    return Err(error);
                }
                Ok(uploads[&sending.upload].finished)
            })?;
            sending.offset += much as u64;
            sending.finished = done;
            if !done && !go_on(sending.offset) {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn send_same(
        &self,
        sending: &mut Sending,
        from: u64,
        much: u64,
        revision: i64,
    ) -> Answer<bool> {
        if lock(&self.options).is_old {
            return Ok(false);
        }
        self.call("send_same", || {
            let mut uploads = lock(&self.uploads);
            let upload = uploads.get_mut(&sending.upload);
            let upload = upload.ok_or_else(|| refused(404, "not_found"))?;
            if upload.bytes.len() as u64 != sending.offset {
                return Err(refused(409, "offset"));
            }
            if self.revision(&sending.file) != Some(revision) {
                return Err(refused(412, "revision"));
            }
            let bytes = self.bytes(&sending.file).unwrap_or_default();
            assert!(
                sending.offset + much < sending.size,
                "the last part is sent"
            );
            assert!(much.is_multiple_of(sending.part), "whole parts alone");
            upload
                .bytes
                .extend(&bytes[from as usize..][..much as usize]);
            self.taken.fetch_add(much, Ordering::Relaxed);
            Ok(())
        })?;
        sending.offset += much;
        Ok(true)
    }
    fn send_end(&self, id: &str) {
        let _ = self.call("send_end", || {
            lock(&self.uploads).remove(id);
            Ok(())
        });
    }
    fn make_folder(&self, folder: &str, name: &str) -> Answer<Entry> {
        self.call("make_folder", || {
            self.may(folder, |rights| rights.add)?;
            let id = self.folder(folder, name);
            let items = lock(&self.items);
            Ok(self.entry(&items, &id).expect("just made"))
        })
    }
    fn shift(&self, id: &str, name: Option<&str>, folder: Option<&str>) -> Answer<Entry> {
        self.call("shift", || {
            if name.is_some() {
                self.may(id, |rights| rights.edit)?;
            }
            if let Some(folder) = folder {
                self.may(id, |rights| rights.shift)?;
                self.may(folder, |rights| rights.add)?;
                let items = lock(&self.items);
                let mut at = folder;
                while at != MINE {
                    if at == id {
                        return Err(refused(400, "into itself"));
                    }
                    at = &items[at].parent;
                }
            }
            self.change(id, |item| {
                item.name = name.map_or_else(|| item.name.clone(), Into::into);
                item.parent = folder.map_or_else(|| item.parent.clone(), Into::into);
            });
            let items = lock(&self.items);
            Ok(self.entry(&items, id).expect("it is there"))
        })
    }
    fn trash(&self, id: &str) -> Answer<()> {
        self.call("trash", || {
            self.may(id, |rights| rights.trash)?;
            self.change(id, |item| item.trashed = true);
            Ok(())
        })
    }
}
