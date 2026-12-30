//! Versions of a file that do not have its name. After a conflict there are two, and the person says which one it is
//! to be. And what a newer version from Drive took the place of is put by for a month, since Drive keeps no earlier
//! versions of an uploaded file.

use crate::{
    act::why_here,
    engine::Engine,
    files::Kind,
    known::Fault,
    names::HOLD,
    remote::Id,
    report::{Conflict, Keep, TakenOut, Why},
    tree::{Found, Nodes, on_disk, split},
};
use std::{
    io,
    path::{Path, PathBuf},
};

/// The folder in the hidden one where they are, one folder for each day.
pub const OLD: &str = "replaced";
/// Where they are in a synced folder.
pub fn folder(root: &Path) -> PathBuf {
    root.join(HOLD).join(OLD)
}
/// Days after which a version goes that was put by: as long as things stay in Drive's trash.
const DAYS: i64 = 30;
/// More than this is not put by altogether. The oldest go first.
const MOST_OLD: u64 = 2 * 1024 * 1024 * 1024;
/// How often they are looked through.
const LOOK_MS: i64 = 60 * 60 * 1000;
const MOST_CONFLICTS: usize = 200;
/// The setting that says which file is about to give its place to the person's version, and where it is put by.
const RESOLVING: &str = "resolving";

impl Engine {
    // Conflicts.

    pub(crate) fn remember_conflict(
        &mut self,
        copy: &str,
        of: &str,
        id: Option<&str>,
    ) -> Result<(), Fault> {
        // Another one that had this name is no longer there, and what is said about this one is not about that.
        self.conflicts.retain(|other| other.copy != copy);
        self.conflicts.push(Conflict {
            copy: copy.to_owned(),
            of: of.to_owned(),
            id: id.map(Id::from),
            at_ms: self.now(),
        });
        if self.conflicts.len() > MOST_CONFLICTS {
            self.conflicts.remove(0);
        }
        self.known.set("conflicts", &self.conflicts)
    }

    /// Finds out which conflicts are still open: both versions have to be here.
    pub(crate) fn look_at_conflicts(&mut self, nodes: &Nodes, found: &Found) {
        self.open_conflicts.clear();
        for conflict in &self.conflicts {
            let is_file = |path: &str| {
                let node = nodes.all.iter().find(|node| node.path == path);
                node.is_some_and(|node| node.seen.kind == Kind::File)
            };
            // The file itself may have another name by now.
            let at = conflict.id.as_ref().and_then(|id| found.node_of.get(id));
            let of = at.map_or(&conflict.of, |at| &nodes.all[*at].path);
            if of != &conflict.copy && is_file(&conflict.copy) && is_file(of) {
                let of = of.clone();
                self.open_conflicts.push(Conflict {
                    of,
                    ..conflict.clone()
                });
            }
        }
    }
    /// Nothing moves any more. A conflict of which only one version is left is none, however that came.
    pub(crate) fn settle_conflicts(&mut self) -> Result<(), Fault> {
        if self.tree.unread().is_empty() && self.conflicts != self.open_conflicts {
            self.known.set("conflicts", &self.open_conflicts)?;
            self.conflicts = self.open_conflicts.clone();
        }
        let still: Vec<TakenOut> = self.still_taken_out().cloned().collect();
        if self.taken_out != still {
            self.known.set("taken out", &still)?;
            self.taken_out = still;
        }
        Ok(())
    }

    /// What the person says about a conflict. The answer is why it could not be done.
    pub fn resolve(&mut self, copy: &str, keep: Keep) -> Result<Option<Why>, Fault> {
        let all = self.open_conflicts.iter().chain(&self.conflicts);
        let Some(conflict) = all.clone().find(|conflict| conflict.copy == copy).cloned() else {
            return Ok(None);
        };
        let mine = on_disk(&self.root, &conflict.copy);
        let theirs = on_disk(&self.root, &conflict.of);
        let is_open = match keep {
            Keep::Mine => self.is_open(&conflict.copy) || self.is_open(&conflict.of),
            Keep::Theirs => self.is_open(&conflict.copy),
            Keep::Both => false,
        };
        if is_open {
            return Ok(Some(Why::InUse));
        }
        let done = match keep {
            Keep::Both => Ok(()),
            // From here it goes to Drive's trash too, as everything that the person removes.
            Keep::Theirs => self.files.trash(&mine),
            // The file is changed as if a program had saved it, and goes to Drive as its next version.
            Keep::Mine => match self.files.look(&mine) {
                Ok(_) => self.put_in_place_of(&conflict, &mine, &theirs)?,
                // Nothing leaves its place for a version that is gone.
                Err(error) => Err(error),
            },
        };
        self.touched(&conflict.copy);
        self.touched(&conflict.of);
        if let Err(error) = done {
            return Ok(Some(why_here(&error)));
        }
        self.conflicts.retain(|other| other.copy != copy);
        self.open_conflicts.retain(|other| other.copy != copy);
        self.known.set("conflicts", &self.conflicts)?;
        Ok(None)
    }

    /// Between the two moves of a disk that cannot exchange two files, the file is in neither place. That it was no
    /// wish of the person's is written down, so that it goes back after a break.
    fn put_in_place_of(
        &mut self,
        conflict: &Conflict,
        mine: &Path,
        theirs: &Path,
    ) -> Result<io::Result<()>, Fault> {
        let old = match self.place_by(split(&conflict.of).1) {
            Ok(old) => old,
            Err(error) => return Ok(Err(error)),
        };
        let within = old.strip_prefix(&self.root).unwrap_or(&old);
        self.known.set(RESOLVING, &Some((&conflict.of, within)))?;
        let done = self.files.replace(mine, theirs, &old);
        let done = done.and_then(|()| self.keep_folder_of(theirs));
        self.known.set(RESOLVING, &None::<(String, PathBuf)>)?;
        Ok(done)
    }
    pub(crate) fn mend_resolving(&mut self) -> Result<(), Fault> {
        let resolving: Option<Option<(String, PathBuf)>> = self.known.setting(RESOLVING)?;
        if let Some((of, old)) = resolving.flatten() {
            // Never in the place of what is there: then it was done.
            let _ = self
                .files
                .place(&self.root.join(old), &on_disk(&self.root, &of));
            self.known.set(RESOLVING, &None::<(String, PathBuf)>)?;
        }
        Ok(())
    }

    // What was replaced.

    fn old_folder(&self) -> PathBuf {
        folder(&self.root)
    }
    fn today(&self) -> jiff::ZonedDateTime {
        let now = jiff::Timestamp::from_millisecond(self.now()).unwrap_or_default();
        now.to_zoned_datetime(jiff::tz::TimeZone::system())
    }

    /// A free place for a version that is put by, under the file's name and the time.
    fn place_by(&self, name: &str) -> io::Result<PathBuf> {
        let now = self.today();
        let folder = self.old_folder();
        let day = folder.join(now.strftime("%Y-%m-%d").to_string());
        for folder in [&self.hold_folder(), &folder, &day] {
            match self.files.make_folder(folder) {
                Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
                _ => {}
            }
        }
        let time = now.strftime("%H.%M.%S").to_string();
        let mut number = 1;
        loop {
            let more = match number {
                1 => format!(" ({time})"),
                number => format!(" ({time} {number})"),
            };
            let name = crate::names::with(name, &more, false, self.files.system());
            let path = day.join(name);
            match self.files.look(&path) {
                Ok(_) => number += 1,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(path),
                Err(error) => return Err(error),
            }
        }
    }
    /// Puts the bytes at `old` by, which both sides had agreed on and a newer version took the place of.
    pub(crate) fn put_by(&self, old: &Path, name: &str) -> io::Result<()> {
        // What a program still writes into it is found there too.
        let worth = !name.ends_with(crate::link::ENDING)
            && (self.files.look(old)?.size <= MOST_OLD / 2 || self.files.in_use(old));
        if worth && let Ok(to) = self.place_by(name) {
            let _ = self.files.set_read_only(old, false);
            if self.files.place(old, &to).is_ok() {
                return Ok(());
            }
        }
        self.dispose(old)
    }

    /// Removes what was put by long ago, and the oldest of it where it is too much.
    pub(crate) fn look_through_old(&mut self) {
        let now = self.now();
        if self.looked_through.is_none_or(|at| now >= at + LOOK_MS) {
            self.looked_through = Some(now);
            self.remove_but(MOST_OLD);
        }
    }
    /// Removes all of it.
    pub(crate) fn remove_old(&self) {
        self.remove_but(0);
    }
    fn remove_but(&self, most: u64) {
        let folder = self.old_folder();
        let Ok(days) = self.files.list(&folder) else {
            return;
        };
        let mut days: Vec<String> = days
            .into_iter()
            .filter(|(_, seen)| seen.kind == Kind::Folder)
            .filter_map(|(name, _)| name.into_string().ok())
            .collect();
        days.sort_unstable();
        let today = self.today().date();
        let last = today.saturating_sub(jiff::ToSpan::days(DAYS));
        let mut all = 0;
        // From the newest on, so that what is too much is the oldest.
        for day in days.iter().rev() {
            let Ok(date) = day.parse::<jiff::civil::Date>() else {
                continue;
            };
            let day = folder.join(day);
            let mut files = self.files.list(&day).unwrap_or_default();
            files.sort_by(|one, other| other.0.cmp(&one.0));
            let mut left = files.len();
            for (name, seen) in files {
                all += seen.size;
                let goes = date < last || all > most || most == 0;
                if goes && self.files.remove(&day.join(name)).is_ok() {
                    left -= 1;
                }
            }
            if left == 0 {
                let _ = self.files.remove_empty_folder(&day);
            }
        }
        let _ = self.files.remove_empty_folder(&folder);
    }
}
