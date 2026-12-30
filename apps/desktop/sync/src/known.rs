//! What both sides last agreed on, and what the engine was in the middle of. One SQLite file per account, in the
//! application's own folder and never in the synced one. Losing it loses nothing: both sides are then compared anew.
//!
//! What it holds is in memory too. A change is written first, so that memory never says more than the file does.

use crate::{
    files::Seen,
    link,
    remote::{Id, Sending, Sort},
    sums::Blocks,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::HashMap, path::Path, sync::Arc};

pub type Fault = rusqlite::Error;
type Done<T = ()> = Result<T, Fault>;

/// The synced folder itself, as the parent of the folders of Drive that are kept in it.
pub const TOP: &str = "/";

/// An entry both sides agreed on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agreed {
    pub id: Id,
    pub parent: Id,
    pub sort: Kind,
    /// Its name in Drive.
    pub name: String,
    /// Its name on this computer.
    pub here: String,
    /// The name here is not the one the name in Drive stands for, since that one was taken or too long. It gets that
    /// one when it can.
    pub numbered: bool,
    pub revision: i64,
    pub sha256: String,
    /// What the system said about the file when both agreed.
    pub seen: Seen,
    /// The file here was made one that can only be read, since the person may not change it in Drive.
    pub read_only: bool,
    #[serde(default)]
    pub form: Form,
}
impl Agreed {
    /// Whether what is here holds nothing of the entry: a document's link, or the small file that stands for one whose
    /// bytes are only in Drive.
    pub fn is_only_a_name(&self) -> bool {
        self.form == Form::Named || self.sort == Kind::Link
    }
}

/// What of an entry is on this computer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Form {
    /// The file itself, or a document's link.
    #[default]
    Itself,
    /// A small file that says by its name that the bytes are only in Drive (`stand.rs`). `sha256` is that of its text.
    Named,
    /// A file of the system's own under the file's name, which gets the bytes when it is opened. `sha256` is no hash
    /// then, but what `stand::stands_as` writes.
    InPlace,
}
impl Form {
    pub fn is_stand_in(self) -> bool {
        self != Self::Itself
    }
}

/// Whether the bytes of a file, or of all in a folder, are always to be on this computer.
///
/// It is asked once, at the first sync, with `Setting::proposal` chosen beforehand. Later it stands in the menu of a
/// row, as two of which one is chosen, for a folder that is kept and for whatever is in one (`Sync::choose`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Choice {
    /// They come as they come in Drive. "Always keep on this computer".
    #[default]
    Kept,
    /// They come when the file is opened, and stay until the person frees their space. "Fetch when opened". Choosing it
    /// takes nothing away that is here already: that is `Sync::free_up`.
    Fetched,
}

impl Agreed {
    /// What the name here ends in besides the name in Drive.
    pub fn ending(&self) -> Option<&'static str> {
        match (self.sort, self.form) {
            (Kind::Link, _) => Some(link::ENDING),
            (_, Form::Named) => Some(link::IN_DRIVE),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Folder,
    File,
    Link,
}
impl From<&Sort> for Kind {
    fn from(sort: &Sort) -> Self {
        match sort {
            Sort::Folder => Self::Folder,
            Sort::File => Self::File,
            Sort::Document(_) => Self::Link,
        }
    }
}

/// A file that is on its way here, by its name in the folder where it waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coming {
    pub id: Id,
    pub revision: i64,
    /// Its name while it arrives. While it takes its place, what was there is at the same name with `.old`.
    pub name: String,
    pub placing: Option<Placing>,
}
/// Written before a file takes its place, so that a start after a break in between knows whose bytes are where.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placing {
    /// What both agree on once the new bytes are in place.
    pub entry: Agreed,
    /// The bytes that both agreed on before.
    pub before: Option<String>,
    /// Where it goes, from the synced folder on.
    pub to: String,
    /// What it takes the place of under another name: a file and the small one that stands for it are never both here
    /// for long. `before` are its bytes then.
    #[serde(default)]
    pub clears: Option<String>,
}

/// A file that is on its way to Drive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Going {
    /// The file's id in Drive, or where a new one goes.
    pub to: String,
    pub sha256: String,
    pub sending: Sending,
    /// Where it was in the synced folder when it set out, and what it was like: by this it is found under another name.
    pub path: String,
    pub seen: Seen,
}
impl Going {
    /// It makes a file in Drive, instead of changing one.
    pub fn is_new(&self) -> bool {
        self.makes().is_some()
    }
    /// The folder a new file was sent to, and the name it was sent with.
    pub fn makes(&self) -> Option<(&str, &str)> {
        self.to.strip_prefix("new ")?.split_once(' ')
    }
}

/// Something the person may want to know afterwards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Happened {
    pub at_ms: i64,
    pub what: What,
    /// The entry's name, or its path in the synced folder.
    pub name: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum What {
    /// Both sides changed it. The one from this computer is the copy with this name.
    Conflict,
    /// It could only be read in Drive. What was changed here is the copy with this name.
    CopyOfReadOnly,
    /// A version that someone else saved at the same moment was replaced by the one from this computer.
    Replaced,
    TrashedHere,
    TrashedThere,
    /// It became protected in Drive, so that it may not be on this computer.
    RemovedProtected,
    /// Found where a break had left it, and put back.
    Recovered,
    /// Drive refused to move or rename it as it was done here, so it was put back.
    PutBack,
    /// A folder of Drive that was kept here is gone from it, or no longer shared.
    PlaceGone,
}
impl What {
    /// Whether the name is one of a file on this computer.
    pub fn leaves_a_file(self) -> bool {
        matches!(
            self,
            Self::Conflict
                | Self::CopyOfReadOnly
                | Self::Replaced
                | Self::Recovered
                | Self::PutBack
        )
    }
}

/// Which synced folder it is, and whose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub path: String,
    /// Written into the folder too: an empty mount point is not the disk that was there.
    pub mark: String,
}

const LAYOUT: i64 = 1;
const MOST_HAPPENED: i64 = 500;

/// Asked before every change is written: a test ends the engine here.
pub type Before = Arc<dyn Fn() -> bool + Send + Sync>;

pub struct Known {
    store: Connection,
    entries: HashMap<Id, Agreed>,
    before: Option<Before>,
}

impl Known {
    pub fn open(path: &Path) -> Done<Self> {
        let store = Connection::open(path)?;
        store.busy_timeout(std::time::Duration::from_secs(1))?;
        Self::prepare(store)
    }

    pub fn in_memory() -> Self {
        Self::prepare(Connection::open_in_memory().expect("memory is there")).expect("a new store")
    }

    /// Reads everything anew from the store, as a start does.
    pub fn again(self) -> Done<Self> {
        Self::prepare(self.store)
    }

    #[cfg(feature = "testing")]
    pub fn ending_at(mut self, before: Before) -> Self {
        self.before = Some(before);
        self
    }

    fn prepare(store: Connection) -> Done<Self> {
        // Two clients at once would each undo what the other does: the second cannot open it.
        store.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
        store.pragma_update(None, "journal_mode", "WAL")?;
        // Every change is on the disk before the next step: a file that took its place and is not known here would
        // look like the person's own change.
        store.pragma_update(None, "synchronous", "FULL")?;
        let layout: i64 = store.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if layout != LAYOUT {
            store.execute_batch(
                "DROP TABLE IF EXISTS entries; DROP TABLE IF EXISTS coming; DROP TABLE IF EXISTS going;",
            )?;
        }
        store.execute_batch(
            "CREATE TABLE IF NOT EXISTS entries (id TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS coming (id TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS going (id TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS blocks (id TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS settings (id TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS happened (number INTEGER PRIMARY KEY, value TEXT NOT NULL);",
        )?;
        store.pragma_update(None, "user_version", LAYOUT)?;
        let entries = rows::<Agreed>(&store, "entries")?
            .into_iter()
            .map(|entry| (entry.id.clone(), entry))
            .collect();
        Ok(Self {
            store,
            entries,
            before: None,
        })
    }

    fn write<T>(&mut self, act: impl FnOnce(&Transaction) -> Done<T>) -> Done<T> {
        if self.before.as_ref().is_some_and(|before| !before()) {
            return Err(Fault::ExecuteReturnedResults);
        }
        let change = self.store.transaction()?;
        let answer = act(&change)?;
        change.commit()?;
        Ok(answer)
    }

    pub fn entries(&self) -> &HashMap<Id, Agreed> {
        &self.entries
    }

    /// Both agree on where an entry is and what it is called.
    pub fn agree(&mut self, entry: Agreed) -> Done {
        self.write(|store| put(store, "entries", &entry.id, &entry))?;
        self.entries.insert(entry.id.clone(), entry);
        Ok(())
    }

    /// Both agree on several entries at once, which costs the disk as much as one.
    pub fn agree_on_all(&mut self, entries: Vec<Agreed>) -> Done {
        self.write(|store| {
            let mut entries = entries.iter();
            entries.try_for_each(|entry| put(store, "entries", &entry.id, entry))
        })?;
        let entries = entries.into_iter().map(|entry| (entry.id.clone(), entry));
        self.entries.extend(entries);
        Ok(())
    }

    /// Both agree on an entry's bytes too. What brought them here or there is done with. `blocks` are the ones of these
    /// bytes, for a file that is large enough to be worth it.
    pub fn agree_on_bytes(&mut self, entry: Agreed, blocks: Option<&Blocks>) -> Done {
        self.write(|store| {
            put(store, "entries", &entry.id, &entry)?;
            if let Some(blocks) = blocks {
                put(store, "blocks", &entry.id, blocks)?;
            }
            store.execute("DELETE FROM coming WHERE id = ?1", [&entry.id])?;
            store.execute("DELETE FROM going WHERE id = ?1", [&entry.id])
        })?;
        self.entries.insert(entry.id.clone(), entry);
        Ok(())
    }

    /// Both no longer agree on these entries, nor on what was in them.
    pub fn forget(&mut self, ids: &[Id]) -> Done {
        let mut within: HashMap<&str, Vec<&Id>> = HashMap::new();
        for entry in self.entries.values() {
            within.entry(&entry.parent).or_default().push(&entry.id);
        }
        let mut all: Vec<Id> = ids.to_vec();
        let mut at = 0;
        while at < all.len() {
            let more = within.get(all[at].as_str()).into_iter().flatten();
            let more: Vec<Id> = more.map(|id| (*id).clone()).collect();
            all.extend(more);
            at += 1;
        }
        self.write(|store| {
            for id in &all {
                store.execute("DELETE FROM entries WHERE id = ?1", [id])?;
                store.execute("DELETE FROM blocks WHERE id = ?1", [id])?;
            }
            store.execute("DELETE FROM settings WHERE id = 'leaving'", [])
        })?;
        for id in &all {
            self.entries.remove(id);
        }
        Ok(())
    }

    /// The blocks of the bytes both agree on, where they are known.
    pub fn blocks(&self, id: &str) -> Option<Blocks> {
        let agreed = self.entries.get(id)?;
        let blocks: Blocks = one(&self.store, "blocks", id).ok()??;
        (blocks.sha256 == agreed.sha256).then_some(blocks)
    }

    /// An entry is about to go to this computer's trash, because it is gone in Drive. After a break, that it is not
    /// here must not look like the person's own doing.
    pub fn leaves(&mut self, id: &str) -> Done {
        self.set("leaving", &id)
    }

    pub fn coming(&self, id: &str) -> Done<Option<Coming>> {
        one(&self.store, "coming", id)
    }
    pub fn comings(&self) -> Done<Vec<Coming>> {
        rows(&self.store, "coming")
    }
    pub fn comes(&mut self, coming: &Coming) -> Done {
        self.write(|store| put(store, "coming", &coming.id, coming))
    }
    pub fn came(&mut self, id: &str) -> Done {
        self.write(|store| store.execute("DELETE FROM coming WHERE id = ?1", [id]))
            .map(drop)
    }

    /// `key` is what the file is here: its id, or its path while it is new.
    pub fn goings(&self) -> Done<HashMap<String, Going>> {
        let mut asked = self.store.prepare("SELECT id, value FROM going")?;
        let read = |row: &rusqlite::Row| Ok((row.get(0)?, row.get::<_, String>(1)?));
        let mut all = HashMap::new();
        for row in asked.query_map([], read)? {
            let (key, text) = row?;
            all.extend(serde_json::from_str(&text).ok().map(|going| (key, going)));
        }
        Ok(all)
    }
    pub fn goes(&mut self, key: &str, going: &Going) -> Done {
        self.write(|store| put(store, "going", key, going))
    }
    pub fn went(&mut self, key: &str) -> Done {
        self.write(|store| store.execute("DELETE FROM going WHERE id = ?1", [key]))
            .map(drop)
    }

    pub fn setting<T: DeserializeOwned>(&self, name: &str) -> Done<Option<T>> {
        one(&self.store, "settings", name)
    }
    pub fn set(&mut self, name: &str, value: &impl Serialize) -> Done {
        self.write(|store| put(store, "settings", name, value))
    }

    pub fn happened(&mut self, happened: &Happened) -> Done {
        let text = serde_json::to_string(happened).expect("plain data");
        self.write(|store| {
            store.execute("INSERT INTO happened (value) VALUES (?1)", [text])?;
            store.execute(
                "DELETE FROM happened WHERE number <= (SELECT MAX(number) FROM happened) - ?1",
                [MOST_HAPPENED],
            )
        })
        .map(drop)
    }

    /// The newest first.
    pub fn history(&self, most: usize) -> Vec<Happened> {
        let read = || -> Done<Vec<Happened>> {
            let mut asked = self
                .store
                .prepare("SELECT value FROM happened ORDER BY number DESC LIMIT ?1")?;
            let texts = asked.query_map([most as i64], |row| row.get::<_, String>(0))?;
            Ok(texts
                .flatten()
                .filter_map(|text| serde_json::from_str(&text).ok())
                .collect())
        };
        read().unwrap_or_default()
    }

    /// Forgets the folder and everything about it.
    pub fn clear(&mut self) -> Done {
        self.write(|store| {
            store.execute_batch(
                "DELETE FROM entries; DELETE FROM blocks; DELETE FROM coming; DELETE FROM going; DELETE FROM settings; DELETE FROM happened;",
            )
        })?;
        self.entries.clear();
        Ok(())
    }
}

fn put(store: &Connection, table: &str, id: &str, value: &impl Serialize) -> Done {
    let text = serde_json::to_string(value).expect("what is kept is plain data");
    store
        .execute(
            &format!("INSERT INTO {table} VALUES (?1, ?2) ON CONFLICT DO UPDATE SET value = excluded.value"),
            params![id, text],
        )
        .map(drop)
}

fn one<T: DeserializeOwned>(store: &Connection, table: &str, id: &str) -> Done<Option<T>> {
    let text: Option<String> = store
        .query_row(
            &format!("SELECT value FROM {table} WHERE id = ?1"),
            [id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
}

fn rows<T: DeserializeOwned>(store: &Connection, table: &str) -> Done<Vec<T>> {
    let mut asked = store.prepare(&format!("SELECT value FROM {table}"))?;
    let texts = asked.query_map([], |row| row.get::<_, String>(0))?;
    let mut all = vec![];
    for text in texts {
        // An entry that cannot be read is one both do not agree on: it is compared anew.
        all.extend(serde_json::from_str(&text?).ok());
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files;

    pub fn entry(id: &str, parent: &str) -> Agreed {
        Agreed {
            id: id.into(),
            parent: parent.into(),
            sort: Kind::Folder,
            name: id.into(),
            here: id.into(),
            numbered: false,
            revision: 0,
            sha256: String::new(),
            seen: Seen {
                kind: files::Kind::Folder,
                size: 0,
                modified: 1,
                changed: 1,
                identity: None,
                read_only: false,
                away: false,
                pin: Default::default(),
                marked: false,
            },
            read_only: false,
            form: Default::default(),
        }
    }

    /// What clients wrote before there was anything that only stood for a file.
    #[test]
    fn a_store_from_before_stand_ins_is_read() {
        let seen = r#"{"kind":"File","size":3,"modified":1,"changed":1,"identity":null,"read_only":false}"#;
        let rest = format!(r#""revision":2,"sha256":"ab","seen":{seen},"read_only":false}}"#);
        let agreed = |id: &str| {
            format!(
                r#"{{"id":"{id}","parent":"/","sort":"File","name":"a","here":"a","numbered":false,{rest}"#
            )
        };
        let coming = format!(
            r#"{{"id":"b","revision":2,"name":"w","placing":{{"entry":{},"before":null,"to":"a"}}}}"#,
            agreed("b")
        );
        let known = Known::in_memory();
        for (table, id, value) in [("entries", "a", agreed("a")), ("coming", "b", coming)] {
            let text = format!("INSERT INTO {table} (id, value) VALUES (?1, ?2)");
            known.store.execute(&text, [id, &value]).unwrap();
        }
        let known = known.again().unwrap();
        let one = &known.entries()["a"];
        assert_eq!((one.form, one.seen.away), (Form::Itself, false));
        let placing = known.coming("b").unwrap().unwrap().placing.unwrap();
        assert_eq!(
            (placing.clears.clone(), placing.entry.form),
            (None, one.form)
        );
    }

    #[test]
    fn what_both_agreed_on_is_there_after_a_start() {
        let path = std::env::temp_dir().join(format!("ows-known-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut known = Known::open(&path).unwrap();
        for (id, parent) in [("a", TOP), ("b", "a"), ("c", "b"), ("d", TOP)] {
            known.agree(entry(id, parent)).unwrap();
        }
        known.set("paused", &true).unwrap();
        for number in 0..MOST_HAPPENED + 20 {
            let happened = Happened {
                at_ms: number,
                what: What::Conflict,
                name: "a".into(),
            };
            known.happened(&happened).unwrap();
        }
        drop(known);
        let mut known = Known::open(&path).unwrap();
        assert_eq!(known.entries().len(), 4);
        known.forget(&["a".into()]).unwrap();
        assert_eq!(known.entries().keys().collect::<Vec<_>>(), ["d"]);
        assert_eq!(known.setting("paused").unwrap(), Some(true));
        assert_eq!(known.history(1)[0].at_ms, MOST_HAPPENED + 19);
        assert_eq!(known.history(9999).len() as i64, MOST_HAPPENED);
        // What a break keeps from being written is not in memory either.
        let mut known = known.ending_at(Arc::new(|| false));
        assert!(known.agree(entry("e", TOP)).is_err());
        assert!(known.forget(&["d".into()]).is_err());
        assert_eq!(known.entries().keys().collect::<Vec<_>>(), ["d"]);
        drop(known);
        for ending in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{ending}", path.display()));
        }
    }
}
