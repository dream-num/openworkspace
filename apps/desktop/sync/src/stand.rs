//! Files whose bytes are only in Drive. What stands for one here is a file of the system's own under the same name,
//! where there is such a thing (`files::Stands`), and otherwise a small one whose name says it: "Report.pdf.indrive".
//! Neither has a byte of the file, so neither is ever given to Drive, compared, or put by.
//!
//! The person chooses for each folder that is kept, and for whatever is in it, whether the bytes are always here or
//! come when a file is opened. What was opened stays until they free its space. That happens only to a file whose
//! bytes Drive has at this moment, that nobody has open, and that nobody changed.

use crate::{
    act::{Next, why_here},
    carry::sha256_of,
    decide::Want,
    engine::{Engine, Stop},
    files::{Kind, Pin, Seen, is_absent},
    first::Much,
    known::{self, Agreed, Choice, Coming, Fault, Form, Placing, TOP, What},
    link::DocumentLink,
    mend::has_no_place,
    plan::{Act, name_with},
    remote::{Entry, Id, MINE, Sort},
    report::{Conflict, State},
    run::Fetched,
    settle::aside,
    tree::{Found, Inner, Nodes, on_disk, split, stands_for, within},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io,
    path::{Path, PathBuf},
};

/// So many entries are shown as being in step at once. Other things wait meanwhile.
const MARKED_AT_ONCE: usize = 200;

/// How much of something is on this computer, how much of it is only in Drive, and how much is not here yet and is to
/// come, be it with its bytes or as what stands for them. To be shown as "12 GB here, 80 GB only in Drive", as "12 of
/// 20 GB" while something comes, and as one number where it is all here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Amount {
    pub here: Much,
    pub away: Much,
    pub coming: Much,
}

/// An entry of Drive as the person chooses about it, in the dialog that looks into a folder that is kept
/// (`Sync::inside`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inside {
    pub id: Id,
    pub name: String,
    pub is_folder: bool,
    /// The kind of a document of the workspace, "sheet" for example. It is a link here and has no bytes, so there is
    /// nothing to choose about it. None for a folder and for a file.
    pub document: Option<String>,
    /// What counts for it, whether said of it or of a folder it is in.
    pub choice: Choice,
    /// The person said so of this one, and not of a folder it is in. To be marked, since it differs from what is
    /// around it.
    pub is_own: bool,
    pub amount: Amount,
    /// It is not here at all: protected, or not come yet. What is left out is not in the list.
    pub is_missing: bool,
}

/// What `Agreed::sha256` is for a file of the system's own that stands for another. It is the hash of nothing.
pub(crate) fn stands_as(id: &str, revision: i64) -> String {
    format!("{revision} of {id}")
}

/// What decides where the bytes of an entry are wanted.
pub(crate) struct Wishes<'a> {
    pub all: &'a HashMap<Id, Entry>,
    pub places: &'a [Id],
    pub choices: &'a BTreeMap<Id, Choice>,
    pub freeing: &'a BTreeSet<Id>,
    pub opened: &'a HashSet<Id>,
    pub conflicts: &'a [Conflict],
}
impl<'a> Wishes<'a> {
    pub fn want(&self, id: &str) -> Want {
        if self.opened.contains(id) {
            return Want::Bytes;
        }
        if self.freeing.contains(id) {
            // Both versions stay until the person said which one it is to be.
            let is_open = |conflict: &Conflict| conflict.id.as_deref() == Some(id);
            return if self.conflicts.iter().any(is_open) {
                Want::AsItIs
            } else {
                Want::Space
            };
        }
        match self.choice(id).1 {
            Choice::Kept => Want::Bytes,
            Choice::Fetched => Want::AsItIs,
        }
    }
    /// What was chosen for an entry or the nearest folder over it, and for which one. Without a choice all is here.
    fn choice(&self, id: &str) -> (Option<&'a str>, Choice) {
        let mut at = id;
        if self.choices.is_empty() {
            return (None, Choice::Kept);
        }
        for _ in 0..=self.all.len() {
            if let Some((id, choice)) = self.choices.get_key_value(at) {
                return (Some(id), *choice);
            }
            if at == MINE || self.places.iter().any(|place| place == at) {
                break;
            }
            match self.all.get_key_value(at).map(|(_, entry)| &entry.parent) {
                Some(Some(above)) => at = above,
                _ => break,
            }
        }
        (None, Choice::Kept)
    }
}

/// Which of some folders and files an entry is in, or is itself: the nearest of them.
struct Nearest<'a> {
    of: HashMap<&'a str, Option<&'a str>>,
}
impl<'a> Nearest<'a> {
    fn new(some: &BTreeSet<&'a Id>) -> Self {
        let some = some.iter().map(|id| id.as_str());
        Self {
            of: some.map(|id| (id, Some(id))).collect(),
        }
    }
    fn to(&mut self, id: &'a str, above: impl Fn(&str) -> Option<&'a str>) -> Option<&'a str> {
        let mut way = vec![];
        let mut at = id;
        let nearest = loop {
            if let Some(nearest) = self.of.get(at) {
                break *nearest;
            }
            way.push(at);
            // No way is so long, and this one leads in a circle.
            let next = above(at).filter(|_| way.len() < 10_000);
            match next {
                Some(next) => at = next,
                None => break None,
            }
        };
        self.of.extend(way.into_iter().map(|id| (id, nearest)));
        nearest
    }
}

impl Amount {
    fn count(&mut self, entry: &Agreed, all: &HashMap<Id, Entry>) {
        if entry.form.is_stand_in() {
            let there = all.get(&entry.id).map_or(0, |entry| entry.size);
            self.away.add(there);
        } else {
            self.here.add(entry.seen.size);
        }
    }
    fn add(&mut self, other: Self) {
        let both = |one: Much, other: Much| Much {
            files: one.files + other.files,
            bytes: one.bytes + other.bytes,
        };
        self.here = both(self.here, other.here);
        self.away = both(self.away, other.away);
        self.coming = both(self.coming, other.coming);
    }
}

impl Engine {
    fn wishes(&self) -> Wishes<'_> {
        Wishes {
            all: &self.all,
            places: &self.places,
            choices: &self.choices,
            freeing: &self.freeing,
            opened: &self.opened,
            conflicts: &self.conflicts,
        }
    }
    pub fn choice(&self, id: &str) -> Choice {
        self.wishes().choice(id).1
    }
    /// What the person chose, but for the folders that are kept: those say it themselves.
    pub fn choices(&self) -> impl Iterator<Item = (&Id, Choice)> {
        let inner = |id: &&Id| !self.places.iter().any(|place| place == *id);
        let choices = self.choices.iter();
        choices
            .filter(move |(id, _)| inner(id))
            .map(|(id, choice)| (id, *choice))
    }
    /// For a folder that is kept, and for whatever something else was chosen for.
    pub fn amount(&self, id: &str) -> Amount {
        self.amounts.get(id).copied().unwrap_or_default()
    }
    /// What was to come at the last look, but for what came since.
    fn still_comes(&self) -> impl Iterator<Item = &(Id, u64)> {
        let known = self.known.entries();
        self.coming.iter().filter(|(id, _)| !known.contains_key(id))
    }
    pub(crate) fn count_amounts(&self) -> HashMap<Id, Amount> {
        let known = self.known.entries();
        let above_here = |id: &str| known.get(id).map(|entry| entry.parent.as_str());
        let above_there = |id: &str| self.all.get(id)?.parent.as_deref();
        // The person may have chosen something for a folder that is kept, too.
        let some: BTreeSet<&Id> = self.places.iter().chain(self.choices.keys()).collect();
        let mut amounts: HashMap<&str, Amount> = HashMap::new();
        let mut nearest = Nearest::new(&some);
        for entry in known
            .values()
            .filter(|entry| entry.sort == known::Kind::File)
        {
            if let Some(it) = nearest.to(&entry.id, above_here) {
                amounts.entry(it).or_default().count(entry, &self.all);
            }
        }
        let mut nearest = Nearest::new(&some);
        for (id, size) in self.still_comes() {
            if let Some(it) = nearest.to(id, above_there) {
                amounts.entry(it).or_default().coming.add(*size);
            }
        }
        // What is in a folder with a choice of its own is in the folders around it too.
        let mut sums: HashMap<Id, Amount> = HashMap::new();
        for (id, amount) in amounts {
            for other in &some {
                if *other == id || self.is_within(id, other) {
                    sums.entry((*other).clone()).or_default().add(amount);
                }
            }
        }
        sums
    }
    /// Where an entry is in the synced folder, or would be.
    pub fn way_to(&self, id: &str) -> Inner {
        let mut names = vec![];
        let mut at = id;
        for _ in 0..=self.all.len() {
            let known = self.known.entries().get(at);
            names.push(known.map_or_else(|| self.name_of(at), |known| known.here.clone()));
            if self.places.iter().any(|place| place == at) {
                break;
            }
            let there = self.all.get(at).and_then(|entry| entry.parent.as_deref());
            match there.or(known.map(|known| known.parent.as_str())) {
                Some(above) if above != TOP => at = above,
                _ => break,
            }
        }
        names.reverse();
        names.join("/")
    }
    pub fn is_folder(&self, id: &str) -> bool {
        id == MINE
            || self
                .all
                .get(id)
                .is_none_or(|entry| entry.sort == Sort::Folder)
    }

    // What the person chooses.

    /// The bytes of a file, or of everything in a folder, are always here from now on, or come when they are asked for.
    /// What was chosen for something in it goes. What is here already stays here.
    pub fn choose(&mut self, id: &str, choice: Choice) -> Result<(), Fault> {
        let mut choices = self.choices.clone();
        choices.retain(|other, _| other != id && !self.is_within(other, id));
        let above = Wishes {
            choices: &choices,
            ..self.wishes()
        };
        // What nobody read from Drive yet may be in a folder with another answer.
        let is_read = self.all.contains_key(id) || self.places.iter().any(|place| place == id);
        if !is_read || above.choice(id).1 != choice {
            choices.insert(id.to_owned(), choice);
        }
        if choices != self.choices {
            self.known.set("choices", &choices)?;
            self.choices = choices;
        }
        self.wished = true;
        if choice == Choice::Kept {
            let still = self.freeing.iter();
            let still = still.filter(|other| *other != id && !self.is_within(other, id));
            self.free_these(still.cloned().collect())?;
        }
        Ok(())
    }
    /// The space that a file, or everything in a folder, takes here is free again, as soon as Drive has all of it. From
    /// then on the bytes come when they are asked for.
    pub fn free_up(&mut self, id: &str) -> Result<(), Fault> {
        self.choose(id, Choice::Fetched)?;
        self.opened
            .retain(|other| other != id && !is_in(&self.all, other, id));
        let known = self.known.entries().values();
        let files = known.filter(|entry| {
            entry.sort == known::Kind::File
                && !entry.form.is_stand_in()
                && (entry.id == id || self.is_within(&entry.id, id))
        });
        let mut freeing = self.freeing.clone();
        freeing.extend(files.map(|entry| entry.id.clone()));
        self.emptying.push(id.to_owned());
        self.free_these(freeing)
    }
    /// The same for what the system brought here itself: files that nobody agreed on yet, and parts of files.
    pub(crate) fn empty(&mut self, nodes: &Nodes, found: &Found) -> Result<(), Fault> {
        let emptying = std::mem::take(&mut self.emptying);
        let (Some(stands), false) = (self.files.stands(), emptying.is_empty()) else {
            return Ok(());
        };
        let mut freeing = self.freeing.clone();
        for entry in self.known.entries().values() {
            let is_it = |id: &Id| *id == entry.id || self.is_within(&entry.id, id);
            let node = found.node_of.get(&entry.id).map(|at| &nodes.all[*at]);
            let Some(node) = node.filter(|_| entry.form == Form::InPlace) else {
                continue;
            };
            if !emptying.iter().any(is_it) {
            } else if node.seen.away {
                // Where somebody has it open it stays as it is, and so does what of it is here.
                let _ = stands.empty(&on_disk(&self.root, &node.path));
            } else {
                freeing.insert(entry.id.clone());
            }
        }
        self.free_these(freeing)
    }
    fn free_these(&mut self, freeing: BTreeSet<Id>) -> Result<(), Fault> {
        if freeing != self.freeing {
            self.known.set("freeing", &freeing)?;
            self.freeing = freeing;
        }
        Ok(())
    }
    /// Somebody opened a file whose bytes are only in Drive. They come before everything else.
    pub fn open_up(&mut self, id: &str) {
        self.later.remove(id);
        self.opened.insert(id.to_owned());
        self.wished = true;
    }
    /// What became of a file that somebody waits for. None while it is on its way.
    pub(crate) fn fetched(&self, id: &str, state: &State) -> Option<Fetched> {
        let known = self.known.entries().get(id);
        if let Some(known) = known.filter(|known| known.sort == known::Kind::File)
            && !known.form.is_stand_in()
        {
            let folder = self.folder_here(&known.parent)?;
            let path = on_disk(&self.root, &within(&folder, &known.here));
            return Some(Fetched::Here(path));
        }
        match state {
            // What is there and what is here is not known yet.
            State::Looking => None,
            State::Working | State::Even if known.is_none() => Some(Fetched::Unknown),
            State::Working | State::Even => {
                let later = self.later.get(id)?;
                Some(Fetched::Not(later.trouble.why.clone()))
            }
            state => Some(Fetched::While(state.clone())),
        }
    }
    /// Nobody chooses about what is no longer kept here.
    pub(crate) fn unchoose(&mut self, id: &str) -> Result<(), Fault> {
        let mut choices = self.choices.clone();
        choices.retain(|other, _| other != id && !self.is_within(other, id));
        if choices != self.choices {
            self.known.set("choices", &choices)?;
            self.choices = choices;
        }
        Ok(())
    }
    /// Wishes that came true, or that are about nothing any more.
    pub(crate) fn tidy_wishes(&mut self, nodes: &Nodes, found: &Found) -> Result<(), Fault> {
        let entries = self.known.entries();
        let has_come = |id: &Id| {
            let node = found.node_of.get(id).map(|at| &nodes.all[*at]);
            node.is_some_and(|node| !node.seen.away)
        };
        let is_here = |id: &Id| {
            let known = entries.get(id);
            known.is_some_and(|entry| match entry.form {
                _ if entry.sort != known::Kind::File => false,
                Form::Itself => true,
                Form::Named => false,
                // Its bytes came, and the engine agrees on that next.
                Form::InPlace => has_come(id),
            })
        };
        let has_bytes = |id: &Id| self.all.get(id).is_some_and(|entry| entry.size > 0);
        let still = self.freeing.iter();
        let still = still.filter(|id| is_here(id) && has_bytes(id));
        let still = still.cloned().collect();
        self.opened.retain(|id| {
            entries
                .get(id)
                .is_some_and(|entry| entry.form.is_stand_in())
        });
        self.free_these(still)
    }

    /// What is in a folder that is kept, or the kept folders themselves for `TOP`, as the person chooses about it.
    pub fn inside(&self, folder: &str) -> Vec<Inside> {
        let known = self.known.entries();
        let mut amounts: HashMap<&str, Amount> = HashMap::new();
        for entry in known
            .values()
            .filter(|entry| entry.sort == known::Kind::File)
        {
            // Up to the one that is in this folder.
            let mut at = entry;
            for _ in 0..=known.len() {
                if at.parent == folder {
                    let amount = amounts.entry(&at.id).or_default();
                    amount.count(entry, &self.all);
                    break;
                }
                let Some(above) = known.get(&at.parent) else {
                    break;
                };
                at = above;
            }
        }
        for (id, size) in self.still_comes() {
            let mut at = id;
            for _ in 0..=self.all.len() {
                match self.all.get(at).and_then(|entry| entry.parent.as_ref()) {
                    Some(above) if above == folder => {
                        amounts.entry(at).or_default().coming.add(*size);
                        break;
                    }
                    Some(above) => at = above,
                    None => break,
                }
            }
        }
        let is_out = |id: &str| self.without().iter().any(|out| out == id);
        let inside = self.all.values().filter(|entry| {
            !entry.trashed && entry.parent.as_deref() == Some(folder) && !is_out(&entry.id)
        });
        let mut inside: Vec<Inside> = inside
            .map(|entry| self.told(entry, amounts.get(entry.id.as_str())))
            .collect();
        inside.sort_by(|one, other| {
            let key = |inside: &Inside| (!inside.is_folder, inside.name.to_lowercase());
            key(one).cmp(&key(other)).then(one.id.cmp(&other.id))
        });
        inside
    }

    /// The same about these entries, wherever each of them is. What is not in the folder is not in the answer.
    pub fn about(&self, ids: &[Id]) -> Vec<Inside> {
        let known = self.known.entries();
        let is_kept = |id: &str| {
            let mut at = id;
            for _ in 0..=self.all.len() {
                if self.without().iter().any(|out| out == at) {
                    return false;
                }
                if self.places.iter().any(|place| place == at) {
                    return true;
                }
                match self.all.get(at).and_then(|entry| entry.parent.as_deref()) {
                    Some(above) => at = above,
                    None => return false,
                }
            }
            false
        };
        let mut amounts: HashMap<&str, Amount> = ids
            .iter()
            .filter(|id| is_kept(id))
            .map(|id| (id.as_str(), Amount::default()))
            .collect();
        for entry in known
            .values()
            .filter(|entry| entry.sort == known::Kind::File)
        {
            let mut at = entry;
            for _ in 0..=known.len() {
                if let Some(amount) = amounts.get_mut(at.id.as_str()) {
                    amount.count(entry, &self.all);
                }
                let Some(above) = known.get(&at.parent) else {
                    break;
                };
                at = above;
            }
        }
        for (id, size) in self.still_comes() {
            let mut at = id;
            for _ in 0..=self.all.len() {
                if let Some(amount) = amounts.get_mut(at.as_str()) {
                    amount.coming.add(*size);
                }
                match self.all.get(at).and_then(|entry| entry.parent.as_ref()) {
                    Some(above) => at = above,
                    None => break,
                }
            }
        }
        let there = amounts.iter().filter_map(|(id, amount)| {
            let entry = self.all.get(*id).filter(|entry| !entry.trashed)?;
            Some(self.told(entry, Some(amount)))
        });
        there.collect()
    }
    fn told(&self, entry: &Entry, amount: Option<&Amount>) -> Inside {
        let (own, choice) = self.wishes().choice(&entry.id);
        Inside {
            is_own: own == Some(entry.id.as_str()),
            choice,
            id: entry.id.clone(),
            name: entry.name.clone(),
            is_folder: entry.sort == Sort::Folder,
            document: match &entry.sort {
                Sort::Document(kind) => Some(kind.clone()),
                _ => None,
            },
            amount: amount.copied().unwrap_or_default(),
            is_missing: !self.known.entries().contains_key(&entry.id),
        }
    }

    // What the person says in the system's own windows.

    /// Hears what the person told the system to do with files, as Explorer's menu does. A folder comes before what is in
    /// it, so that one answer for a folder is one and not a thousand.
    pub(crate) fn hear_pins(&mut self, nodes: &Nodes, found: &Found) -> Result<(), Stop> {
        if self.files.stands().is_none() {
            return Ok(());
        }
        let mut heard = vec![];
        for (at, node) in nodes.all.iter().enumerate() {
            let Some(id) = found.id_of.get(&at) else {
                continue;
            };
            let entry = &self.known.entries()[id];
            let (before, now) = (entry.seen.pin, node.seen.pin);
            if before == now {
                continue;
            }
            let mut entry = entry.clone();
            entry.seen.pin = now;
            match now {
                Pin::Kept if self.choice(id) != Choice::Kept => self.choose(id, Choice::Kept)?,
                Pin::Freed => self.free_up(id)?,
                Pin::None if before == Pin::Kept => {
                    let (by, choice) = self.wishes().choice(id);
                    if by.is_some() && choice == Choice::Kept {
                        self.choose(id, Choice::Fetched)?;
                    }
                }
                Pin::None | Pin::Kept => {}
            }
            heard.push(entry);
        }
        if !heard.is_empty() {
            self.known.agree_on_all(heard)?;
        }
        Ok(())
    }

    /// Shows what is in step as being so in the system's own windows. Answers whether there is more of it.
    pub(crate) fn mark(&mut self, nodes: &Nodes, found: &Found) -> Result<bool, Stop> {
        if self.files.stands().is_none() {
            return Ok(false);
        }
        let mut marked = vec![];
        let mut more = false;
        for (at, node) in nodes.all.iter().enumerate() {
            let Some(entry) = found
                .id_of
                .get(&at)
                .and_then(|id| self.known.entries().get(id))
            else {
                continue;
            };
            let id = &entry.id;
            let (own, choice) = self.wishes().choice(id);
            let pin = match (choice, node.seen.pin) {
                (Choice::Kept, _) if own == Some(id.as_str()) => Pin::Kept,
                (Choice::Fetched, Pin::Kept) | (Choice::Kept, Pin::Freed) => Pin::None,
                (_, pin) => pin,
            };
            let is_folder = node.seen.kind == Kind::Folder;
            let in_step = is_folder || node.seen == entry.seen;
            if !in_step
                || (node.seen.marked && node.seen.pin == pin)
                || self.unmarked.contains(id)
                || self.going.contains_key(id)
                || self.later.contains_key(id)
            {
                continue;
            }
            if marked.len() == MARKED_AT_ONCE {
                more = true;
                break;
            }
            let path = on_disk(&self.root, &node.path);
            let done = self.files.stands().map(|stands| {
                let was = (!is_folder).then_some(&node.seen);
                stands.mark(&path, id, entry.revision, pin, was)?;
                self.files.look(&path)
            });
            match done {
                Some(Ok(seen)) if is_folder || self.still(&path, &node.seen) == Some(seen) => {
                    // A mark is a change of the file itself, though of nothing in it.
                    let entry = entry.clone();
                    marked.push(Agreed { seen, ..entry });
                }
                // Somebody is at it, or it cannot have one. It is a mark and no more.
                _ => drop(self.unmarked.insert(id.clone())),
            }
        }
        if !marked.is_empty() {
            for entry in &marked {
                // What a mark says is seen at the next look.
                let path = found.node_of.get(&entry.id).map(|at| &nodes.all[*at].path);
                if let Some(path) = path.cloned() {
                    self.touched(&path);
                }
            }
            self.known.agree_on_all(marked)?;
        }
        Ok(more)
    }

    // What stands for files.

    /// The name of such a small file while it is written. It is another one than that of the bytes, which may be on
    /// their way at the same time.
    pub(crate) fn written_as(id: &str) -> String {
        format!("{}.in.part", Self::waits_as(id).trim_end_matches(".part"))
    }
    /// Writes one where files wait, and answers the hash of its text.
    fn write_stand_in(&self, entry: &Entry) -> io::Result<(String, Seen)> {
        let bytes = DocumentLink::to_file(&self.remote.address(), &entry.id).write();
        let waits = self.carrier.hold(&Self::written_as(&entry.id));
        match self.files.remove(&waits) {
            Err(error) if !is_absent(&error) => return Err(error),
            _ => {}
        }
        let mut file = self.files.write(&waits, false)?;
        file.write_all(&bytes)?;
        file.keep()?;
        drop(file);
        self.files.dress(&waits, entry.modified_ms, false, None)?;
        Ok((sha256_of(&bytes), self.files.look(&waits)?))
    }

    /// Makes what stands for these entries. Both agree on all of them together, once their names are on the disk. One
    /// that a break leaves in between says itself what it stands for.
    pub(crate) fn stand_in(
        &mut self,
        acts: Vec<Act>,
        nodes: &Nodes,
        found: &Found,
    ) -> Result<Next, Stop> {
        let mut next = Next::Waits;
        let mut made: BTreeMap<Id, Vec<Agreed>> = BTreeMap::new();
        for act in acts {
            let Act::StandIn { id, name } = act else {
                continue;
            };
            let (Some(entry), Some(parent)) = (self.all.get(&id).cloned(), self.parent_there(&id))
            else {
                continue;
            };
            let Some(folder) = found.node_of.get(&parent).map(|at| &nodes.all[*at].path) else {
                continue;
            };
            let to = within(folder, &name);
            let target = on_disk(&self.root, &to);
            self.touched(&to);
            let stands = match self.files.stands() {
                Some(stands) => stands
                    .make(&target, &entry, !entry.rights.edit)
                    .and_then(|()| self.files.look(&target))
                    // One that a program opened at once has its bytes already, which the next look then finds. One
                    // that somebody wrote into at once is a file of theirs.
                    .and_then(|seen| match seen.away || seen.marked {
                        true => Ok(Seen { away: true, ..seen }),
                        false => Err(io::ErrorKind::ResourceBusy.into()),
                    })
                    .map(|seen| (Form::InPlace, stands_as(&id, entry.revision), seen)),
                None => self.write_stand_in(&entry).and_then(|(sha256, its)| {
                    let waits = self.carrier.hold(&Self::written_as(&id));
                    if let Err(error) = self.files.place(&waits, &target) {
                        let _ = self.files.remove(&waits);
                        return Err(error);
                    }
                    let seen = self.still(&target, &its).unwrap_or(its);
                    Ok((Form::Named, sha256, seen))
                }),
            };
            match stands {
                Ok((form, sha256, seen)) => {
                    let bytes = (entry.revision, sha256);
                    let read_only = form == Form::InPlace && !entry.rights.edit;
                    let agreed = self.agreement(&entry, &parent, &to, bytes, seen, read_only);
                    made.entry(parent)
                        .or_default()
                        .push(self.standing(agreed, form));
                    next = Next::Again;
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    if self.in_the_way(&id, &to, None) == Next::Again {
                        next = Next::Again;
                    }
                }
                Err(error) => self.wait(&id, &to, Some(&id), why_here(&error), None),
            }
        }
        let mut agreed = vec![];
        for (parent, entries) in made {
            let folder = &nodes.all[found.node_of[&parent]].path;
            match self.files.keep_names(&on_disk(&self.root, folder)) {
                Ok(()) => agreed.extend(entries),
                Err(error) => {
                    for entry in entries {
                        let path = within(folder, &entry.here);
                        self.wait(&entry.id, &path, Some(&entry.id), why_here(&error), None);
                    }
                }
            }
        }
        for entry in &agreed {
            self.later.remove(&entry.id);
            if self.going.contains_key(&entry.id) {
                self.gone_with(&entry.id)?;
            }
        }
        self.known.agree_on_all(agreed)?;
        Ok(next)
    }
    /// The same agreement about what only stands for the file.
    fn standing(&self, agreed: Agreed, form: Form) -> Agreed {
        let mut agreed = Agreed { form, ..agreed };
        let whole = name_with(&agreed.name, agreed.ending(), self.files.system());
        agreed.numbered = whole != agreed.here;
        agreed
    }

    /// Both agree on what stands here for an entry already.
    pub(crate) fn agree_stand_in(
        &mut self,
        id: &str,
        parent: &str,
        path: &str,
        seen: Seen,
    ) -> Result<Next, Stop> {
        let Some(entry) = self.all.get(id).cloned() else {
            return Ok(Next::On);
        };
        let at = on_disk(&self.root, path);
        let stands = if seen.away {
            let of = self.files.stands().and_then(|stands| stands.of(&at));
            of.filter(|(of, _)| of == id).map(|(_, revision)| {
                let sha256 = stands_as(id, revision);
                (Form::InPlace, revision, sha256)
            })
        } else {
            let read = crate::carry::sha256_at(self.files.as_ref(), &at).ok();
            read.filter(|_| self.files.look(&at).is_ok_and(|now| now == seen))
                .map(|sha256| (Form::Named, entry.revision, sha256))
        };
        let Some((form, revision, sha256)) = stands else {
            self.touched(path);
            return Ok(Next::Again);
        };
        let agreed = self.agreement(&entry, parent, path, (revision, sha256), seen, false);
        let agreed = self.standing(agreed, form);
        self.agree(Agreed {
            read_only: seen.read_only,
            ..agreed
        })?;
        Ok(Next::Again)
    }

    /// Drive has another version of what is only there. What stands for it says so.
    pub(crate) fn renew(&mut self, id: &str, path: &str, seen: Seen) -> Result<Next, Stop> {
        let (Some(entry), known) = (self.all.get(id).cloned(), &self.known.entries()[id]) else {
            return Ok(Next::On);
        };
        let known = known.clone();
        let at = on_disk(&self.root, path);
        self.touched(path);
        if self.files.look(&at).ok() != Some(seen) {
            return Ok(Next::Again);
        }
        let is_in_place = seen.away;
        let read_only = is_in_place && !entry.rights.edit;
        let renewed = if is_in_place {
            let stands = self.files.stands().ok_or(io::ErrorKind::Unsupported);
            let stands = stands.map_err(io::Error::from);
            stands.and_then(|stands| stands.renew(&at, &entry, read_only))
        } else {
            self.files.dress(&at, entry.modified_ms, false, None)
        };
        let sha256 = if is_in_place {
            stands_as(id, entry.revision)
        } else {
            known.sha256.clone()
        };
        let now = renewed.and_then(|()| match is_in_place {
            true => {
                // As with a new one: one that was opened at once has the bytes of this version already.
                let seen = self.files.look(&at)?;
                let is_it = seen.away || seen.marked;
                Ok(is_it.then(|| (Seen { away: true, ..seen }, sha256.clone())))
            }
            false => self.bytes_at(&at),
        });
        match now {
            // Somebody wrote into it at the same moment.
            Ok(now) if now.as_ref().is_none_or(|(_, now)| *now != sha256) => Ok(Next::Again),
            Ok(now) => {
                let seen = now.map_or(seen, |(seen, _)| seen);
                self.agree(Agreed {
                    revision: entry.revision,
                    sha256,
                    seen,
                    read_only,
                    form: if is_in_place {
                        Form::InPlace
                    } else {
                        known.form
                    },
                    ..known
                })?;
                Ok(Next::Again)
            }
            Err(error) => {
                self.stays(id, path, &error, Some(seen));
                Ok(Next::Waits)
            }
        }
    }

    /// A program opened a file, and the system put its bytes where only a stand-in was.
    pub(crate) fn arrived(
        &mut self,
        id: &str,
        path: &str,
        seen: Seen,
        sha256: String,
    ) -> Result<Next, Stop> {
        let known = self.known.entries()[id].clone();
        let at = on_disk(&self.root, path);
        let of = self.files.stands().and_then(|stands| stands.of(&at));
        let of = of.filter(|(of, _)| of == id).map(|(_, revision)| revision);
        let revision = of.unwrap_or(known.revision);
        let mut agreed = Agreed {
            revision,
            sha256,
            seen,
            form: Form::Itself,
            ..known
        };
        // Whoever wrote into it can have set its time back, so these bytes are Drive's only where Drive says so. Its
        // versions have no hash of a file that nobody changed since it was made, and its blocks do. For a version that
        // is gone it knows neither: there the system says whether somebody wrote into it.
        let hash = self.remote.hash(id, revision).and_then(|hash| match hash {
            Some(hash) => Ok(Some(hash)),
            None => {
                let blocks = self.remote.blocks(id, revision)?;
                Ok(blocks.map(|blocks| blocks.sha256))
            }
        });
        let hash = match hash {
            Ok(hash) => hash,
            Err(error) => {
                self.refused(error)?;
                None
            }
        };
        let is_written = || {
            let stands = self.files.stands();
            stands.is_none_or(|stands| stands.is_written(&at))
        };
        if hash.is_none() && is_written() {
            agreed.sha256 = stands_as(id, revision);
            agreed.seen.modified = 0;
        } else if let Some(hash) = hash.filter(|hash| *hash != agreed.sha256) {
            agreed.sha256 = hash;
            agreed.seen.modified = 0;
        }
        self.passes(path, false, seen.size);
        self.agreed(agreed)?;
        Ok(Next::Again)
    }

    // Space.

    /// Whether Drive has the bytes that both agreed on, now. None where the entry is another one by now.
    fn is_in_drive(&mut self, id: &str, seen: &Seen) -> Result<Option<bool>, Stop> {
        let now = self.remote.one(id).map_err(|error| self.broken(error))?;
        let known = &self.known.entries()[id];
        let (revision, sha256) = (known.revision, known.sha256.clone());
        let is_it = now.as_ref() == self.all.get(id)
            && now.is_some_and(|now| {
                !now.trashed && now.revision == revision && now.size == seen.size
            });
        if !is_it {
            self.changed_there(Some(id));
            return Ok(None);
        }
        match self.remote.hash(id, revision) {
            // Drive knows no hash of a file that was never changed. Its version is the one that came or went whole.
            Ok(hash) => Ok(Some(hash.is_none_or(|hash| hash == sha256))),
            Err(error) => {
                self.refused(error)?;
                self.changed_there(Some(id));
                Ok(None)
            }
        }
    }

    /// Gives up the bytes of a file. `name` is that of what stands for it.
    pub(crate) fn free(
        &mut self,
        id: &str,
        path: &str,
        seen: Seen,
        name: &str,
    ) -> Result<Next, Stop> {
        let target = on_disk(&self.root, path);
        self.touched(path);
        if self.files.look(&target).ok() != Some(seen) {
            return Ok(Next::Again);
        }
        if self.is_open(path) || self.files.in_use(&target) {
            self.wait(id, path, Some(id), crate::report::Why::InUse, Some(seen));
            return Ok(Next::Waits);
        }
        match self.is_in_drive(id, &seen)? {
            Some(true) => {}
            Some(false) => {
                // Whatever Drive has, it is not this. Both are compared anew, and nothing is given up.
                self.known.forget(&[id.to_owned()])?;
                return Ok(Next::Again);
            }
            None => return Ok(Next::Again),
        }
        let known = self.known.entries()[id].clone();
        if let Some(stands) = self.files.stands() {
            let freed = stands.free(&target, id, known.revision, &seen);
            return match freed.and_then(|()| self.files.look(&target)) {
                // A program opened it at once, and its bytes are here again.
                Ok(seen) if !seen.away => Ok(Next::Again),
                Ok(seen) => {
                    self.later.remove(id);
                    self.agree(Agreed {
                        form: Form::InPlace,
                        sha256: stands_as(id, known.revision),
                        seen,
                        ..known
                    })?;
                    Ok(Next::Again)
                }
                Err(error) => {
                    self.stays(id, path, &error, Some(seen));
                    Ok(Next::Waits)
                }
            };
        }
        self.free_by_name(known, path, seen, name)
    }

    /// The small file comes first and the large one goes then, so that there is always one of them. What is written into
    /// the large one in the last moment brings it back.
    fn free_by_name(
        &mut self,
        known: Agreed,
        path: &str,
        seen: Seen,
        name: &str,
    ) -> Result<Next, Stop> {
        let id = known.id.clone();
        let Some(entry) = self.all.get(&id).cloned() else {
            return Ok(Next::On);
        };
        let to = within(split(path).0, name);
        let (target, stands) = (on_disk(&self.root, path), on_disk(&self.root, &to));
        let written = Self::written_as(&id);
        let (waits, old) = (
            self.carrier.hold(&written),
            self.carrier.hold(&aside(&written)),
        );
        let (sha256, its) = match self.write_stand_in(&entry) {
            Ok(written) => written,
            Err(error) => {
                self.wait(&id, path, Some(&id), why_here(&error), Some(seen));
                return Ok(Next::Waits);
            }
        };
        let before = Some(known.sha256.clone());
        let agreed = Agreed {
            here: name.to_owned(),
            sha256,
            seen: its,
            read_only: false,
            ..known
        };
        let agreed = self.standing(agreed, Form::Named);
        self.known.comes(&Coming {
            id: id.clone(),
            revision: agreed.revision,
            name: written,
            placing: Some(Placing {
                entry: agreed.clone(),
                before,
                to: to.clone(),
                clears: Some(path.to_owned()),
            }),
        })?;
        self.touched(&to);
        let placed = self.files.place(&waits, &stands).and_then(|()| {
            self.keep_folder_of(&stands)?;
            self.files.place(&target, &old)?;
            self.keep_folder_of(&target)?;
            // Who opened it since goes on with this file, wherever it is, so it has to come back.
            if self.still(&old, &seen).is_none() || self.files.in_use(&old) {
                return Ok(false);
            }
            self.files.remove(&old)?;
            self.keep_folder_of(&old)?;
            Ok(true)
        });
        match placed {
            Ok(true) => {
                let seen = self.still(&stands, &its).unwrap_or(its);
                self.agreed(Agreed { seen, ..agreed })?;
                Ok(Next::Again)
            }
            // Whatever is where now, the note about it stands and is read before anything else happens.
            Ok(false) => {
                self.mend_at = Some(0);
                Ok(Next::Again)
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                self.mend_at = Some(0);
                Ok(self.in_the_way(&id, &to, Some((path, seen))))
            }
            Err(error) => {
                self.mend_at = Some(0);
                self.stays(&id, path, &error, Some(seen));
                Ok(Next::Waits)
            }
        }
    }

    /// A break came while a file took the place of what stood for it, or the other way round. Where the new one is not
    /// there, or somebody wrote into the old one, everything goes back to what both agreed on. Answers whether that is
    /// done: nothing is where it cannot be told yet.
    pub(crate) fn mend_two(
        &mut self,
        coming: &Coming,
        placing: &Placing,
        clears: &str,
    ) -> Result<(), Stop> {
        let (new, other) = (
            on_disk(&self.root, &placing.to),
            on_disk(&self.root, clears),
        );
        let old = self.carrier.hold(&aside(&coming.name));
        let waits = self.carrier.hold(&coming.name);
        let read = || -> io::Result<_> {
            let new = self.bytes_at(&new)?;
            Ok((new, self.bytes_at(&other)?, self.bytes_at(&old)?))
        };
        let (there, beside, set_aside) = match read() {
            Ok(read) => read,
            Err(error) => {
                self.mend_later(&coming.id, clears, &error);
                return Ok(());
            }
        };
        // What leads to another entry and got the name meanwhile has none of its bytes.
        let beside = beside.filter(|(seen, _)| {
            let mut others = self.known.entries().values();
            !others.any(|other| other.id != coming.id && stands_for(other, seen))
        });
        let is_before = |bytes: &Option<(Seen, String)>| {
            bytes.as_ref().map(|(_, hash)| hash) == placing.before.as_ref()
        };
        let arrived = there.filter(|(_, hash)| *hash == placing.entry.sha256);
        // Where it has no place any more, what is to become of it is decided below.
        let back = || match self.files.place(&old, &other) {
            Err(error) if !has_no_place(&error) => Err(error),
            _ => Ok(()),
        };
        let mut rewritten = false;
        let mended = (|| -> io::Result<bool> {
            let Some(arrived) = &arrived else {
                // Nothing took a place, or somebody took it away again. The other goes back to its own.
                if set_aside.is_some() && beside.is_none() {
                    back()?;
                }
                return Ok(false);
            };
            if placing.entry.form == Form::Itself {
                // The bytes are here. What stood for them goes, as long as it is that.
                if let (Some((seen, _)), None) = (&beside, &set_aside)
                    && is_before(&beside)
                {
                    // What somebody writes into it in this moment is recovered from there below.
                    self.clear_stand_in(&other, seen, &old)?;
                }
                return Ok(true);
            }
            let may_go = is_before(&set_aside) && !self.files.in_use(&old);
            if beside.is_none() && (set_aside.is_none() || may_go) {
                if set_aside.is_some() {
                    self.files.remove(&old)?;
                }
                return Ok(true);
            }
            // The file is here still or again, or has bytes that nobody else has.
            if set_aside.is_some() && beside.is_none() {
                back()?;
            }
            if !self.clear_stand_in(&new, &arrived.0, &waits)? {
                rewritten = true;
            }
            Ok(false)
        })();
        let left = match &mended {
            // Something else has its name by now.
            Ok(_) if self.files.look(&old).is_ok() => {
                if is_before(&set_aside) {
                    self.dispose(&old)
                } else {
                    self.recover(&old, clears, What::Conflict, Some(&coming.id))?
                }
            }
            _ => Ok(()),
        };
        let left = match left {
            Ok(()) if rewritten => {
                self.recover(&waits, &placing.to, What::Conflict, Some(&coming.id))?
            }
            left => left,
        };
        let kept = || {
            let folders = [&new, &other, &old].map(|path| self.keep_folder_of(path));
            let errors = folders.into_iter().filter_map(Result::err);
            errors.into_iter().find(|error| !is_absent(error))
        };
        let mended = left.and(mended).and_then(|done| match kept() {
            Some(error) => Err(error),
            None => Ok(done),
        });
        match (mended, arrived) {
            (Err(error), _) => {
                // Without the note, nobody would know later whose bytes these are.
                self.mend_later(&coming.id, clears, &error);
                Ok(())
            }
            (Ok(true), Some((seen, _))) => {
                let entry = Agreed {
                    seen,
                    ..placing.entry.clone()
                };
                Ok(self.known.agree_on_bytes(entry, None)?)
            }
            _ => Ok(self.known.comes(&Coming {
                placing: None,
                ..coming.clone()
            })?),
        }
    }

    /// The file whose bytes just came takes the place of the small one that stood for it. Answers where that one is.
    pub(crate) fn stood_at(&self, known: &Agreed) -> Option<Inner> {
        let is_it = |path: &Inner| {
            let seen = self.files.look(&on_disk(&self.root, path));
            seen.is_ok_and(|seen| seen == known.seen)
        };
        let last = self.folders.get(&known.id).filter(|path| is_it(path));
        last.cloned().or_else(|| {
            let path = within(&self.folder_here(&known.parent)?, &known.here);
            is_it(&path).then_some(path)
        })
    }
    /// Removes what stood for a file.
    ///
    /// It is put to `old` first and looked at there, where nobody finds it any more. Answers whether that is done:
    /// not where somebody wrote into it in the last moment, and what they wrote is at `old` then.
    pub(crate) fn clear_stand_in(&self, path: &Path, seen: &Seen, old: &Path) -> io::Result<bool> {
        if self.files.look(path).ok() != Some(*seen) {
            // Somebody took it away, or wrote into it: then it is theirs.
            return Ok(true);
        }
        self.files.place(path, old)?;
        self.keep_folder_of(path)?;
        self.keep_folder_of(old)?;
        if self.still(old, seen).is_none() {
            return Ok(false);
        }
        self.dispose(old)?;
        self.keep_folder_of(old)?;
        Ok(true)
    }

    /// The files that stand here for others under names of their own.
    pub(crate) fn stand_ins(&self) -> Vec<PathBuf> {
        let known = self.known.entries().values();
        let named = known.filter(|entry| entry.form == Form::Named);
        let paths = named.filter_map(|entry| self.stood_at(entry));
        paths.map(|path| on_disk(&self.root, &path)).collect()
    }
}

/// Whether an entry is in this folder, however deep.
pub(crate) fn is_in(all: &HashMap<Id, Entry>, id: &str, folder: &str) -> bool {
    let mut at = all.get(id);
    for _ in 0..=all.len() {
        match at.and_then(|entry| entry.parent.as_deref()) {
            Some(above) if above == folder => return true,
            Some(above) => at = all.get(above),
            None => return false,
        }
    }
    false
}
