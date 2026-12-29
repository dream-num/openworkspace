//! What the client keeps on the computer (decision 0139, item 12), in one file and three tables:
//!
//! - `answers`: what the workspace said last, so that a start and a break in the network show something at once. It is a
//!   cache: it has a limit, what nobody looked at goes first, and all of it may be thrown away at any time.
//! - `own`: what a person wrote here and the workspace does not have yet, such as a message that waits, and what they
//!   arranged for themselves. No cleaning takes it; signing out does.
//! - `choices`: what was chosen for this computer, whoever is signed in.
//!
//! Protected files are never written here.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{SystemTime, UNIX_EPOCH},
};

/// What waits here to be sent is among a person's own under names that begin so: signing out says that it would be lost.
pub const UNSENT: &str = "unsent/";

/// A layout of another version is thrown away, except what is a person's own and the choices.
const VERSION: i64 = 2;
/// Answers nobody looked at in this time go.
const KEPT_MS: i64 = 60 * 24 * 60 * 60 * 1000;
/// A look is noted down once in this time, so that reading does not write each time.
const LOOK_MS: i64 = 60 * 60 * 1000;
/// The most the answers take: what Firefox gives a site, 10 GiB or a tenth of the disk
/// (https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria).
const MOST: u64 = 10 << 30;
/// What is left free on the disk: what Chrome leaves, 2 GiB or a tenth of the disk (`ShouldRemainAvailable` of
/// storage/browser/quota/quota_settings.cc). Where less is free, the answers make room.
const FREE: u64 = 2 << 30;
const FILE: &str = "client.sqlite";
/// The largest answer that is kept. What is larger, such as a film, would push out hundreds of others.
pub(crate) const LARGEST: usize = 64 << 20;
/// How much is written before the limit is looked at again.
const TIDY_AFTER: u64 = 64 << 20;

/// A folder the system names for this program. A name that holds nothing or no whole path counts as none, as the systems
/// have it.
pub fn named_folder(name: &str) -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os(name)?);
    folder.is_absolute().then_some(folder)
}

/// What the answers may take of a disk with this much room and this much of it free, while they take `held`.
fn limit(room: u64, free: u64, held: u64) -> u64 {
    let short = FREE.min(room / 10).saturating_sub(free);
    MOST.min(room / 10).min(held.saturating_sub(short))
}

#[derive(Clone)]
pub struct Store(Arc<Inner>);
struct Inner {
    file: Mutex<Connection>,
    /// A second way into the same file for the answers, some of which are large: what the interface asks for itself, a
    /// choice or a draft, never waits for one of them to be read. In memory there is only one.
    large: Option<Mutex<Connection>>,
    /// Where it is, for the disk's room. None in memory.
    folder: Option<PathBuf>,
    /// What was written since the limit was looked at.
    written: AtomicU64,
}

impl Store {
    /// The client's folder on this system.
    pub fn folder() -> PathBuf {
        let base = if cfg!(target_os = "macos") {
            named_folder("HOME").map(|home| home.join("Library/Application Support"))
        } else if cfg!(windows) {
            named_folder("LOCALAPPDATA")
        } else {
            named_folder("XDG_DATA_HOME")
                .or_else(|| named_folder("HOME").map(|home| home.join(".local/share")))
        };
        base.unwrap_or_else(std::env::temp_dir)
            .join("Open Workspace")
    }

    /// The folder this one is in. None in memory.
    pub fn place(&self) -> Option<PathBuf> {
        self.0.folder.clone()
    }

    /// Opens the store in a folder. A file that is damaged is set aside and begun anew.
    pub fn open(folder: &Path) -> rusqlite::Result<Self> {
        let _ = std::fs::create_dir_all(folder);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700));
        }
        let path = folder.join(FILE);
        let open = || Self::prepare(Connection::open(&path)?, Some(folder.to_owned()));
        open().or_else(|_| {
            let _ = std::fs::rename(&path, folder.join("client.damaged.sqlite"));
            open()
        })
    }

    /// One that ends with the client, for the tests and where the folder cannot be written.
    pub fn in_memory() -> Self {
        Self::prepare(Connection::open_in_memory().expect("memory is there"), None)
            .expect("a new store has its tables")
    }

    fn prepare(file: Connection, folder: Option<PathBuf>) -> rusqlite::Result<Self> {
        // What is thrown away gives its room back to the disk. This holds from the first table on, or once the whole
        // file was written anew.
        file.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
        file.pragma_update(None, "journal_mode", "WAL")?;
        // What a person wrote is on the disk before anybody counts on it. The answers may lose their last ones.
        file.pragma_update(None, "synchronous", "FULL")?;
        let version: i64 = file.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != VERSION {
            file.execute_batch(OWN)?;
            if version == 1 {
                file.execute_batch(FROM_1)?;
            }
            file.execute_batch("DROP TABLE IF EXISTS answers;")?;
            if version != 0 {
                file.execute_batch("VACUUM;")?;
            }
        }
        file.execute_batch(OWN)?;
        file.execute_batch(
            "CREATE TABLE IF NOT EXISTS answers (account TEXT NOT NULL, name TEXT NOT NULL, size INTEGER NOT NULL, used INTEGER NOT NULL, value BLOB NOT NULL, UNIQUE (account, name));
             CREATE INDEX IF NOT EXISTS answers_used ON answers (used, size);
             CREATE TABLE IF NOT EXISTS choices (name TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;",
        )?;
        file.pragma_update(None, "user_version", VERSION)?;
        let large = match &folder {
            Some(folder) => {
                let large = Connection::open(folder.join(FILE))?;
                large.pragma_update(None, "synchronous", "NORMAL")?;
                Some(Mutex::new(large))
            }
            None => None,
        };
        let store = Self(Arc::new(Inner {
            file: Mutex::new(file),
            large,
            folder,
            written: AtomicU64::new(0),
        }));
        store.tidy();
        Ok(store)
    }

    fn with<T>(&self, run: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        on(&self.0.file, run)
    }
    fn with_answers<T>(&self, run: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        on(self.0.large.as_ref().unwrap_or(&self.0.file), run)
    }

    /// The last answer kept under a name for an account, where it can still be read.
    pub fn answer<T: DeserializeOwned>(&self, account: &str, name: &str) -> Option<T> {
        serde_json::from_slice(&self.bytes(account, name)?).ok()
    }
    pub fn keep(&self, account: &str, name: &str, value: &impl Serialize) {
        if let Ok(text) = serde_json::to_vec(value) {
            self.keep_bytes(account, name, &text);
        }
    }

    /// The same as it arrived, for what is no JSON or is not read before it is needed.
    pub fn bytes(&self, account: &str, name: &str) -> Option<Vec<u8>> {
        self.with_answers(|file| {
            let found: Option<(i64, i64, Vec<u8>)> = file
                .prepare_cached(
                    "SELECT rowid, used, value FROM answers WHERE account = ?1 AND name = ?2",
                )?
                .query_row([account, name], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })
                .optional()?;
            let Some((id, used, value)) = found else {
                return Ok(None);
            };
            if used < now() - LOOK_MS {
                file.execute("UPDATE answers SET used = ?2 WHERE rowid = ?1", [id, now()])?;
            }
            Ok(Some(value))
        })?
    }
    pub fn keep_bytes(&self, account: &str, name: &str, value: &[u8]) {
        if value.len() > LARGEST {
            return self.drop_answer(account, name);
        }
        // The same answer again is most of them, and writes nothing.
        let written = self.with_answers(|file| {
            file.prepare_cached(
                "INSERT INTO answers (account, name, size, used, value) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT DO UPDATE SET size = excluded.size, used = excluded.used, value = excluded.value
                 WHERE value IS NOT excluded.value OR used < excluded.used - ?6",
            )?
            .execute(params![account, name, value.len() as i64, now(), value, LOOK_MS])
        });
        if written.is_none_or(|rows| rows == 0) {
            return;
        }
        let size = value.len() as u64;
        if self.0.written.fetch_add(size, Relaxed) + size >= TIDY_AFTER {
            self.tidy();
        }
    }
    /// Whether there is one, without reading it or counting that as a look.
    pub(crate) fn has(&self, account: &str, name: &str) -> bool {
        let found = self.with_answers(|file| {
            file.prepare_cached("SELECT 1 FROM answers WHERE account = ?1 AND name = ?2")?
                .exists([account, name])
        });
        found.unwrap_or(false)
    }
    /// Every answer whose name begins so, in the order of their names.
    pub(crate) fn every(&self, account: &str, begins: &str) -> Vec<Vec<u8>> {
        let found = self.with_answers(|file| {
            let within = "account = ?1 AND name >= ?2 AND name < ?2 || char(1114111)";
            file.prepare_cached(&format!(
                "UPDATE answers SET used = ?3 WHERE {within} AND used < ?3 - ?4"
            ))?
            .execute(params![account, begins, now(), LOOK_MS])?;
            let mut asked = file.prepare_cached(&format!(
                "SELECT value FROM answers WHERE {within} ORDER BY name"
            ))?;
            let found = asked.query_map([account, begins], |row| row.get(0))?;
            found.collect()
        });
        found.unwrap_or_default()
    }
    /// Only signed, content-addressed viewer code can be reused across workspaces.
    pub fn viewer(&self, digest: &str) -> Option<Vec<u8>> {
        self.with_answers(|file| {
            file.query_row(
                "SELECT value FROM answers WHERE name = ?1 LIMIT 1",
                [format!("preview.viewer.{digest}")],
                |row| row.get(0),
            )
            .optional()
        })?
    }

    /// Protect both complete releases even when many optional languages have been used.
    pub fn trim_viewers(&self, account: &str, common: &[String]) {
        self.with_answers(|file| {
            file.execute(
                "DELETE FROM answers WHERE rowid IN (SELECT rowid FROM answers WHERE account=?1
            AND name GLOB 'preview.viewer.*' AND name NOT IN (?2,?3)
            ORDER BY used DESC,rowid DESC LIMIT -1 OFFSET 17)",
                params![
                    account,
                    common.first().map_or("", String::as_str),
                    common.get(1).map_or("", String::as_str)
                ],
            )
        });
    }

    pub fn preview_releases(&self) -> Vec<crate::Release> {
        self.with_answers(|file| {
            let mut query = file.prepare(
                "SELECT value FROM answers WHERE name IN ('preview.release','preview.previous')",
            )?;
            let rows = query.query_map([], |row| row.get::<_, Vec<u8>>(0))?;
            let values = rows.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(values
                .into_iter()
                .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
                .collect())
        })
        .unwrap_or_default()
    }

    /// Takes one answer away, as when the person may not read it any more.
    pub fn drop_answer(&self, account: &str, name: &str) {
        self.with_answers(|file| {
            file.execute(
                "DELETE FROM answers WHERE account = ?1 AND name = ?2",
                [account, name],
            )
        });
    }
    /// The same for every answer whose name begins so.
    pub fn drop_answers(&self, account: &str, begins: &str) {
        self.with_answers(|file| {
            file.execute(
                "DELETE FROM answers WHERE account = ?1 AND substr(name, 1, length(?2)) = ?2",
                [account, begins],
            )
        });
    }

    /// Downloaded preview components have their own lifetime, independent of the HTTP cache.
    pub fn preview_held(&self) -> u64 {
        self.with_answers(|file| {
            file.query_row(
                "SELECT coalesce(sum(size),0) FROM answers WHERE name GLOB 'preview.*'",
                [],
                |row| row.get::<_, i64>(0),
            )
        })
        .unwrap_or(0) as u64
    }
    pub fn clear_previews(&self) {
        self.with_answers(|file| {
            file.execute("DELETE FROM answers WHERE name GLOB 'preview.*'", [])?;
            give_back(file)
        });
    }

    /// How much there is to clear, in bytes.
    pub fn held(&self) -> u64 {
        let sum = "SELECT coalesce(sum(size), 0) FROM answers WHERE instr(account, ' ') > 0 AND name NOT GLOB 'preview.*'";
        let held = self.with_answers(|file| file.query_row(sum, [], |row| row.get::<_, i64>(0)));
        held.unwrap_or(0) as u64
    }
    /// Throws the answers of every account away and gives their room back. What was kept to start without a network,
    /// under an address alone, is small and stays.
    pub fn clear(&self) {
        self.with_answers(|file| {
            file.execute(
                "DELETE FROM answers WHERE instr(account, ' ') > 0 AND name NOT GLOB 'preview.*'",
                [],
            )?;
            give_back(file)
        });
    }
    /// Throws away what nobody looked at for long, and what was looked at longest ago while there is too much.
    fn tidy(&self) {
        let disk = self.0.folder.as_deref().and_then(crate::disk::room);
        self.0.written.store(0, Relaxed);
        self.with_answers(|file| {
            let mut gone = file.execute(
                "DELETE FROM answers WHERE used < ?1 AND name NOT GLOB 'preview.*'",
                [now() - KEPT_MS],
            )?;
            let held = sum(file)?;
            let most = disk.map_or(MOST, |(room, free)| limit(room, free, held));
            if held > most {
                gone += make_room(file, held - most)?;
            }
            if gone > 0 {
                give_back(file)?;
            }
            Ok(())
        });
    }

    /// What the person wrote or arranged under a name.
    pub fn own<T: DeserializeOwned>(&self, account: &str, name: &str) -> Option<T> {
        serde_json::from_str(&self.own_text(account, name)?).ok()
    }
    pub fn keep_own(&self, account: &str, name: &str, value: &impl Serialize) {
        let text = serde_json::to_string(value).expect("what a person wrote is plain data");
        self.keep_own_text(account, name, &text);
    }
    /// The same for what is JSON already, and whether it is on the computer now: whoever hands it over keeps it otherwise.
    pub(crate) fn own_text(&self, account: &str, name: &str) -> Option<String> {
        self.with(|file| {
            file.query_row(
                "SELECT value FROM own WHERE account = ?1 AND name = ?2",
                [account, name],
                |row| row.get(0),
            )
            .optional()
        })?
    }
    pub(crate) fn keep_own_text(&self, account: &str, name: &str, text: &str) -> bool {
        let kept = self.with(|file| {
            file.execute(
                "INSERT INTO own VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET value = excluded.value",
                [account, name, text],
            )
        });
        kept.is_some()
    }
    pub fn drop_own(&self, account: &str, name: &str) {
        self.with(|file| {
            file.execute(
                "DELETE FROM own WHERE account = ?1 AND name = ?2",
                [account, name],
            )
        });
    }
    /// What the first layout had of nobody in particular is of whoever opens the client next, as it was then.
    pub fn claim(&self, account: &str) {
        self.with(|file| {
            file.execute(
                &format!("INSERT OR IGNORE INTO own SELECT ?1, replace(name, 'chat.unsent/', 'unsent/chat/'), value FROM choices WHERE {OF_NOBODY}"),
                [account],
            )?;
            file.execute(&format!("DELETE FROM choices WHERE {OF_NOBODY}"), [])
        });
    }
    /// The names of what an account has here that begin so.
    pub fn owned(&self, account: &str, begins: &str) -> Vec<String> {
        let names = self.with(|file| {
            let mut asked = file.prepare(
                "SELECT name FROM own WHERE account = ?1 AND substr(name, 1, length(?2)) = ?2 ORDER BY name",
            )?;
            let names = asked.query_map([account, begins], |row| row.get(0))?;
            names.collect()
        });
        names.unwrap_or_default()
    }

    /// Forgets the answers of an account, as when its session ended: nobody who opens the client now may read them. What
    /// it has of its own waits for the person to come back.
    pub fn forget(&self, account: &str) {
        self.with_answers(|file| {
            file.execute("DELETE FROM answers WHERE account = ?1", [account])?;
            give_back(file)
        });
    }
    /// Forgets everything of an account: signing out leaves nothing of it.
    pub fn sign_out(&self, account: &str) {
        self.with(|file| file.execute("DELETE FROM own WHERE account = ?1", [account]));
        self.forget(account);
    }

    /// The same for every account there was at an address, as when the workspace itself is taken off this computer.
    pub fn sign_out_of(&self, address: &str) {
        const OF: &str = "WHERE substr(account, 1, length(?1)) = ?1";
        self.with(|file| file.execute(&format!("DELETE FROM own {OF}"), [address]));
        self.with_answers(|file| {
            file.execute(&format!("DELETE FROM answers {OF}"), [address])?;
            give_back(file)
        });
    }

    /// What the person chose on this computer, such as the palette. It holds for every account.
    pub fn choice<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let text: String = self.with(|file| {
            file.query_row("SELECT value FROM choices WHERE name = ?1", [name], |row| {
                row.get(0)
            })
            .optional()
        })??;
        serde_json::from_str(&text).ok()
    }

    pub fn choose(&self, name: &str, value: &impl Serialize) {
        let text = serde_json::to_string(value).expect("a choice is plain data");
        self.with(|file| {
            file.execute(
                "INSERT INTO choices VALUES (?1, ?2) ON CONFLICT DO UPDATE SET value = excluded.value",
                [name, &text],
            )
        });
    }
}

const OWN: &str = "CREATE TABLE IF NOT EXISTS own (account TEXT NOT NULL, name TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (account, name)) WITHOUT ROWID;";
/// The first layout had what a person began among the answers.
const FROM_1: &str = "INSERT OR IGNORE INTO own SELECT account, name, value FROM answers
    WHERE name GLOB 'approvals *' OR name GLOB 'project seen *' OR name IN ('searches', 'visits', 'drive searches');";
/// And what waited to be sent among the choices of the computer, whoever had written it.
const OF_NOBODY: &str =
    "name GLOB 'chat.draft/*' OR name GLOB 'chat.unsent/*' OR name = 'mail/outbox'";

fn on<T>(
    file: &Mutex<Connection>,
    run: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> Option<T> {
    let file = file.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    run(&file).ok()
}

fn sum(file: &Connection) -> rusqlite::Result<u64> {
    file.query_row(
        "SELECT ifnull(sum(size), 0) FROM answers WHERE name NOT GLOB 'preview.*'",
        [],
        |row| row.get::<_, i64>(0),
    )
    .map(|size| size as u64)
}

/// Throws away at least so many bytes, of what was looked at longest ago.
fn make_room(file: &Connection, bytes: u64) -> rusqlite::Result<usize> {
    file.execute(
        "DELETE FROM answers WHERE rowid IN (
            SELECT rowid FROM (SELECT rowid, sum(size) OVER (ORDER BY used, rowid) - size AS before FROM answers WHERE name NOT GLOB 'preview.*') WHERE before < ?1)",
        [bytes as i64],
    )
}

/// Gives the room of what was deleted back to the disk.
fn give_back(file: &Connection) -> rusqlite::Result<()> {
    // Each step of it gives one page back.
    let mut pages = file.prepare("PRAGMA incremental_vacuum")?;
    let mut given = pages.query([])?;
    while given.next()?.is_some() {}
    drop(given);
    file.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own that goes with the test.
    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("ows-store-{}", crate::random::<6>())))
        }
        fn size(&self) -> u64 {
            let files = std::fs::read_dir(&self.0).unwrap();
            files
                .map(|file| file.unwrap().metadata().unwrap().len())
                .sum()
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn answers_are_kept_per_account_and_choices_stay() {
        let folder = Folder::new();
        let store = Store::open(&folder.0).unwrap();
        store.keep("a", "list", &vec![1, 2]);
        store.keep("b", "list", &vec![3]);
        store.choose("palette", &"slack.plum");
        drop(store);
        let store = Store::open(&folder.0).unwrap();
        assert_eq!(store.answer("a", "list"), Some(vec![1, 2]));
        store.forget("a");
        assert_eq!(store.answer::<Vec<i32>>("a", "list"), None);
        assert_eq!(store.answer("b", "list"), Some(vec![3]));
        assert_eq!(store.choice("palette"), Some("slack.plum".to_owned()));
        drop(store);

        for name in ["client.sqlite-wal", "client.sqlite-shm"] {
            let _ = std::fs::remove_file(folder.0.join(name));
        }
        std::fs::write(
            folder.0.join("client.sqlite"),
            "damaged beyond reading, by whatever it was",
        )
        .unwrap();
        let store = Store::open(&folder.0).unwrap();
        assert_eq!(store.answer::<Vec<i32>>("b", "list"), None);
        store.keep("b", "list", &vec![4]);
        assert_eq!(store.answer("b", "list"), Some(vec![4]));
    }

    #[test]
    fn what_a_person_wrote_outlives_every_cleaning_and_goes_when_they_sign_out() {
        let store = Store::in_memory();
        store.keep_own("a 1", "chat.draft/x", &"hello");
        store.keep_own("a 1", "unsent/chat/x", &1);
        store.keep_own("b 1", "chat.draft/x", &"theirs");
        store.keep("a 1", "list", &1);
        store.keep("a", "session", &1);
        store.clear();
        assert_eq!(store.answer::<i32>("a 1", "list"), None);
        assert_eq!(store.answer("a", "session"), Some(1));
        store.forget("a 1");
        assert_eq!(store.own("a 1", "chat.draft/x"), Some("hello".to_owned()));
        assert_eq!(store.owned("a 1", "unsent/"), ["unsent/chat/x"]);
        store.sign_out("a 1");
        assert_eq!(store.own::<String>("a 1", "chat.draft/x"), None);
        assert_eq!(store.own("b 1", "chat.draft/x"), Some("theirs".to_owned()));
    }

    #[test]
    fn what_was_looked_at_longest_ago_goes_first_and_the_disk_has_its_room_back() {
        let folder = Folder::new();
        let store = Store::open(&folder.0).unwrap();
        let large = vec![7u8; 1 << 20];
        for (at, name) in ["old", "middle", "new"].into_iter().enumerate() {
            store.keep_bytes("a 1", name, &large);
            let used = now() - 24 * LOOK_MS + at as i64;
            store.with(|file| {
                file.execute(
                    "UPDATE answers SET used = ?1 WHERE name = ?2",
                    params![used, name],
                )
            });
        }
        assert_eq!(store.held(), 3 << 20);
        // A look makes the oldest the newest.
        assert!(store.bytes("a 1", "old").is_some());
        assert_eq!(store.with(|file| make_room(file, 1)), Some(1));
        assert!(store.bytes("a 1", "middle").is_none());
        assert!(store.bytes("a 1", "old").is_some() && store.bytes("a 1", "new").is_some());
        assert!(folder.size() > 2 << 20);
        store.clear();
        assert_eq!(store.held(), 0);
        assert!(folder.size() < 1 << 18, "{}", folder.size());
    }

    #[test]
    fn the_answers_leave_the_disk_some_room() {
        const GIB: u64 = 1 << 30;
        assert_eq!(limit(1000 * GIB, 500 * GIB, 20 * GIB), 10 * GIB);
        assert_eq!(limit(50 * GIB, 30 * GIB, 20 * GIB), 5 * GIB);
        // Half a GiB is missing from what should be free.
        assert_eq!(limit(1000 * GIB, 3 * GIB / 2, 4 * GIB), 7 * GIB / 2);
        assert_eq!(limit(1000 * GIB, 0, GIB), 0);
    }

    #[test]
    fn the_first_layout_gives_what_a_person_began() {
        let folder = Folder::new();
        std::fs::create_dir_all(&folder.0).unwrap();
        let file = Connection::open(folder.0.join("client.sqlite")).unwrap();
        file.execute_batch(
            "CREATE TABLE answers (account TEXT NOT NULL, name TEXT NOT NULL, value TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (account, name)) WITHOUT ROWID;
             CREATE TABLE choices (name TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
             INSERT INTO answers VALUES ('a 1', 'approvals draft x 1', '\"begun\"', 1), ('a 1', 'list', '1', 1);
             INSERT INTO choices VALUES ('palette', '\"slack.plum\"'), ('chat.draft/x/', '\"hello\"');
             PRAGMA user_version = 1;",
        )
        .unwrap();
        drop(file);
        let store = Store::open(&folder.0).unwrap();
        assert_eq!(
            store.own("a 1", "approvals draft x 1"),
            Some("begun".to_owned())
        );
        assert_eq!(store.answer::<i32>("a 1", "list"), None);
        assert_eq!(store.choice("palette"), Some("slack.plum".to_owned()));
        store.claim("a 1");
        store.claim("b 1");
        assert_eq!(store.own("a 1", "chat.draft/x/"), Some("hello".to_owned()));
        assert_eq!(store.own::<String>("b 1", "chat.draft/x/"), None);
        assert_eq!(store.choice::<String>("chat.draft/x/"), None);
    }
}
