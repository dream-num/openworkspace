//! From the three states of everything to what is done now. Pure: it reads what the engine found and answers acts.
//!
//! What cannot be done yet, such as a file in a folder that is itself new, comes up again when the engine plans after
//! the acts before it. So no act depends on another one of the same plan.

mod gone;
mod new;

use crate::{
    decide::{Do, Here, May, Shift, There, Want, decide, shift},
    files::Seen,
    ignore::Rules,
    known::{Agreed, Form, Kind, TOP},
    link, names,
    names::System,
    remote::{Entry, Id, MINE, Sort},
    report::{Question, Trouble, Why},
    tree::{Found, Inner, Node, Nodes, within},
    view::{View, Where},
};
use std::collections::{BTreeSet, HashMap, HashSet};

/// A file that nobody wrote to for this long is taken as written completely.
pub const QUIET_MS: i64 = 2_000;
/// The same for a small one, which a program writes in one go. A version too many costs next to nothing there.
pub const QUIET_SMALL_MS: i64 = 1_000;
const SMALL: u64 = 1024 * 1024;
/// A file that is missing for this long is gone. Programs remove a file for a moment while they save it.
pub const MISSING_MS: i64 = 5_000;
/// More files than this gone at once are asked about: what OneDrive asks at.
pub const MANY: usize = 200;
/// Also asked about: more than half of everything, unless it is only this many files.
pub const FEW: usize = 10;
/// So many files give up their space at once. Drive is asked about each, and other things wait meanwhile.
const FREED_AT_ONCE: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    // Agreements that need nothing else.
    /// The bytes are the agreed ones, though the system says something changed.
    Touched {
        id: Id,
    },
    AgreeFolder {
        id: Id,
        node: usize,
    },
    AgreeShift {
        id: Id,
        numbered: bool,
    },
    Forget {
        id: Id,
    },
    /// What only stood for it was taken out of the folder. Drive keeps it, and it comes here again.
    TakenOut {
        id: Id,
        path: Inner,
    },
    // Names and folders.
    MakeFolderHere {
        id: Id,
        name: String,
    },
    MakeFolderThere {
        node: usize,
        parent: Id,
    },
    ShiftThere {
        id: Id,
    },
    ShiftHere {
        id: Id,
        name: String,
        numbered: bool,
    },
    ReadOnly {
        id: Id,
        read_only: bool,
    },
    StepAside {
        id: Id,
    },
    // Bytes. A new file here has no id yet and goes by its node.
    Examine {
        node: usize,
    },
    Take {
        id: Id,
        name: String,
    },
    Meet {
        id: Id,
        node: usize,
    },
    Give {
        id: Id,
    },
    GiveNew {
        node: usize,
        parent: Id,
    },
    // What goes away.
    TrashHere {
        id: Id,
        with: Vec<Id>,
        files: usize,
    },
    TrashThere {
        id: Id,
        with: Vec<Id>,
        files: usize,
    },
    RemoveProtected {
        id: Id,
    },
    // Files whose bytes are only in Drive (`stand.rs`).
    /// What stands for an entry comes here, where nothing of it is.
    StandIn {
        id: Id,
        name: String,
    },
    /// It is here already, though both never agreed on it.
    AgreeStandIn {
        id: Id,
        node: usize,
    },
    /// It stands for another version from now on.
    Renew {
        id: Id,
    },
    /// A program opened it, and the bytes are here.
    Arrived {
        id: Id,
        node: usize,
    },
    /// The file gives way to what stands for it, under this name.
    Free {
        id: Id,
        name: String,
    },
    /// What stands for it goes.
    Drop {
        id: Id,
    },
}

#[derive(Debug, Default)]
pub struct Plan {
    pub acts: Vec<Act>,
    pub troubles: Vec<Trouble>,
    pub question: Option<Question>,
    /// What an answer to the question is about.
    pub asked: Vec<Id>,
    /// When something that has to rest for a while has rested.
    pub wake_ms: Option<i64>,
    /// Files that have to go one way or the other, those that rest or wait included.
    pub waiting: usize,
    /// What of Drive is to be here and is not yet, with its size. What never comes is a trouble and not here.
    pub coming: Vec<(Id, u64)>,
    /// What is new here in a folder that is gone from Drive. It goes once the folder is a new one, and is told of where
    /// something keeps that from happening.
    pub held: Vec<Inner>,
}

/// Since when things are as they are: what is new or missing has to stay so for a while.
#[derive(Default)]
pub struct Patience {
    missing: HashMap<Id, i64>,
    resting: HashMap<Inner, (Seen, i64)>,
}
impl Patience {
    fn rested(&mut self, node: &Node, now: i64) -> Option<i64> {
        let known = self
            .resting
            .get(&node.path)
            .filter(|(seen, _)| *seen == node.seen);
        let since = match known {
            Some((_, since)) => *since,
            None => {
                self.resting.insert(node.path.clone(), (node.seen, now));
                now
            }
        };
        let quiet = if node.seen.size < SMALL {
            QUIET_SMALL_MS
        } else {
            QUIET_MS
        };
        (now < since + quiet).then_some(since + quiet)
    }
    fn missed(&mut self, id: &Id, now: i64) -> Option<i64> {
        let since = *self.missing.entry(id.clone()).or_insert(now);
        (now < since + MISSING_MS).then_some(since + MISSING_MS)
    }
    fn tidy(&mut self, found: &Found, nodes: &Nodes, known: &HashMap<Id, Agreed>) {
        self.missing
            .retain(|id, _| known.contains_key(id) && !found.node_of.contains_key(id));
        let paths: HashSet<&str> = nodes.all.iter().map(|node| node.path.as_str()).collect();
        self.resting.retain(|path, _| paths.contains(path.as_str()));
    }
}

/// The entry that a file says it stands for, and which version of it where the file is one of the system's own.
pub type Named = (Id, Option<i64>);

/// Everything the plan is made from.
pub struct Facts<'a> {
    pub system: System,
    pub now: i64,
    pub known: &'a HashMap<Id, Agreed>,
    pub nodes: &'a Nodes,
    pub found: &'a Found,
    pub view: &'a View<'a>,
    /// What the person keeps out by name.
    pub rules: &'a Rules,
    /// Folders that could not be read.
    pub unread: &'a BTreeSet<Inner>,
    /// The bytes behind what the system says about a file, for files that were read.
    pub hash: &'a dyn Fn(&Node) -> Option<String>,
    /// The entry that a file is a link to, or stands for: what it says itself. For one of the system's own also which
    /// version of it.
    pub leads_to: &'a dyn Fn(&Node) -> Option<Named>,
    /// Where the person wants the bytes of an entry.
    pub wants: &'a dyn Fn(&str) -> Want,
    /// The system has files of its own that stand for others (`files::Stands`).
    pub in_place: bool,
    /// Entries of Drive that a file of this computer is just becoming, and where that file is.
    pub becoming: &'a HashMap<Id, Inner>,
    /// Entries that bytes were sent to, where nobody confirmed that they arrived.
    pub sent: &'a dyn Fn(&str) -> bool,
    /// Ids and paths that are on their way, or wait after something did not go.
    pub busy: &'a dyn Fn(&str) -> bool,
    /// Whether something could not be done for this one, which is told and tried again later.
    pub waits: &'a dyn Fn(&str) -> bool,
    /// The person has agreed to these going away.
    pub agreed_to_go: &'a HashSet<Id>,
    /// Drive refused to move or rename these as it was done here.
    pub not_shifted: &'a HashSet<Id>,
    /// Whether what was here of an entry is in the system's bin. Asked where it is gone.
    pub in_bin: &'a dyn Fn(&Agreed) -> bool,
}

pub fn plan(facts: &Facts, patience: &mut Patience) -> Plan {
    patience.tidy(facts.found, facts.nodes, facts.known);
    let mut planner = Planner {
        facts,
        patience,
        plan: Plan::default(),
        done: HashMap::new(),
        taken: HashMap::new(),
        met: HashSet::new(),
        wanted: HashSet::new(),
        freed: 0,
    };
    planner.places();
    if planner.plan.question.is_none() {
        planner.known_files();
        planner.known_folders();
        planner.gone();
        planner.new_there();
        planner.new_here();
    }
    planner.plan
}

struct Planner<'a, 'b> {
    facts: &'a Facts<'a>,
    patience: &'b mut Patience,
    plan: Plan,
    /// What is to be done with each file both agreed on. Nothing where that is not known yet.
    done: HashMap<&'a str, Option<Do>>,
    /// The names in the folders that get new ones, with those this plan gives, and how often each is there.
    taken: HashMap<Option<usize>, HashMap<String, usize>>,
    /// New files here that meet a new one in Drive.
    met: HashSet<usize>,
    /// Folders of Drive that something here has to go into.
    wanted: HashSet<Id>,
    /// How many files give up their space in this plan.
    freed: usize,
}

/// The id of a folder that Drive cannot know.
const NOWHERE: &str = "/nowhere";

impl<'a> Planner<'a, '_> {
    fn node(&self, id: &str) -> Option<(usize, &'a Node)> {
        let at = *self.facts.found.node_of.get(id)?;
        Some((at, &self.facts.nodes.all[at]))
    }
    fn wake(&mut self, at: i64) {
        let sooner = self.plan.wake_ms.is_none_or(|wake| at < wake);
        if sooner {
            self.plan.wake_ms = Some(at);
        }
    }
    /// Whether an entry of Drive would have a name here that is never looked at.
    fn passes_over(&self, entry: &Entry) -> bool {
        names::passed_over(&name_here(entry, self.facts.system))
    }
    /// The id of the folder an entry is in here. None where that one is new and has to be in Drive first.
    fn folder_of(&self, node: &'a Node) -> Option<&'a str> {
        let known = self.facts.found.parent(node);
        if known.is_some() {
            return known;
        }
        let mut at = node.parent;
        while let Some(folder) = at {
            if let Some(id) = self.facts.found.id_of.get(&folder) {
                // The new folder is in one that is gone from Drive: only Drive's place is left for the entry.
                let there = matches!(self.facts.view.find(id), Where::In(..));
                return (!there).then_some(NOWHERE);
            }
            at = self.facts.nodes.all[folder].parent;
        }
        None
    }
    /// Whether it is in a new folder that one of the person's rules keeps out.
    fn is_kept_out(&self, node: &Node) -> bool {
        let mut at = node.parent;
        while let Some(folder) = at.filter(|at| !self.facts.found.id_of.contains_key(at)) {
            let folder = &self.facts.nodes.all[folder];
            if self.facts.rules.hold_back(&folder.path) {
                return true;
            }
            at = folder.parent;
        }
        false
    }
    /// Whether a folder of Drive that is not here is kept out by a rule, by itself or with one it is in.
    fn is_kept_out_there(&self, folder: &str) -> bool {
        let mut at = folder;
        while let (false, None, Where::In(_, above)) = (
            self.facts.rules.is_empty(),
            self.node(at),
            self.facts.view.find(at),
        ) {
            if self.facts.rules.hold_back(&self.path_of(at)) {
                return true;
            }
            at = above;
        }
        false
    }
    fn trouble(&mut self, path: impl Into<Inner>, id: Option<&str>, why: Why) {
        self.plan.troubles.push(Trouble {
            path: path.into(),
            id: id.map(Into::into),
            here: None,
            why,
        });
    }
    /// Where an entry of Drive is here, or would be.
    fn path_of(&self, id: &str) -> Inner {
        if let Some((_, node)) = self.node(id) {
            return node.path.clone();
        }
        let (parent, name) = match (self.facts.known.get(id), self.facts.view.find(id)) {
            (Some(known), _) => (known.parent.as_str(), known.here.clone()),
            (None, Where::In(entry, parent)) => (parent, name_here(entry, self.facts.system)),
            (None, Where::Away(entry)) => return entry.name.clone(),
            (None, Where::Gone) => return String::new(),
        };
        if parent == TOP || parent == id {
            name
        } else {
            within(&self.path_of(parent), &name)
        }
    }
    /// Where the person wants the bytes of an entry. A link has none, and an empty file has none to wait for.
    fn want(&self, entry: &Entry) -> Want {
        if entry.sort != Sort::File || entry.size == 0 {
            return Want::Bytes;
        }
        match (self.facts.wants)(&entry.id) {
            // Nobody knows yet whether what was sent is in Drive.
            Want::Space if (self.facts.sent)(&entry.id) => Want::AsItIs,
            want => want,
        }
    }
    /// A name for an entry in a folder here that nothing there has, `not` it itself.
    fn free(
        &mut self,
        (name, is_folder): (&str, bool),
        ending: Option<&str>,
        folder: Option<usize>,
        not: Option<usize>,
    ) -> (String, bool) {
        let facts = self.facts;
        let key = |name: &str| names::key(name, facts.system);
        let taken = self.taken.entry(folder).or_insert_with(|| {
            let mut names = HashMap::new();
            for at in facts.nodes.of(folder) {
                *names.entry(key(&facts.nodes.all[*at].name)).or_default() += 1;
            }
            names
        });
        let own = not
            .filter(|at| facts.nodes.all[*at].parent == folder)
            .map(|at| key(&facts.nodes.all[at].name));
        let whole = with_ending(name, ending);
        let named = names::free(&whole, is_folder, facts.system, |name| {
            let name = key(name);
            let times = taken.get(&name).copied().unwrap_or(0);
            times > usize::from(Some(&name) == own.as_ref())
        });
        *taken.entry(key(&named.0)).or_default() += 1;
        named
    }

    /// A folder that was chosen to be kept here and is not here any more is never taken as a wish to remove it from
    /// Drive.
    fn places(&mut self) {
        for place in self.facts.view.of(TOP) {
            let known = self.facts.known.contains_key(&place.id);
            if !known || self.node(&place.id).is_some() || !self.facts.unread.is_empty() {
                continue;
            }
            match self.patience.missed(&place.id, self.facts.now) {
                Some(wake) => self.wake(wake),
                None => {
                    self.plan.asked = vec![place.id.clone()];
                    self.plan.question = Some(Question::PlaceGoneHere {
                        id: place.id.clone(),
                        name: self.facts.known[&place.id].here.clone(),
                    });
                    return;
                }
            }
        }
    }

    fn known_files(&mut self) {
        let facts = self.facts;
        let mut entries: Vec<&Agreed> = facts
            .known
            .values()
            .filter(|entry| entry.sort != Kind::Folder)
            .collect();
        entries.sort_unstable_by(|one, other| one.id.cmp(&other.id));
        for entry in entries {
            let done = self.known_file(entry);
            if !matches!(done, Some(Do::Nothing)) {
                self.plan.waiting += 1;
            }
            self.done.insert(&entry.id, done);
        }
    }

    /// Plans for one file, and answers what is to be done with it where that is known. What goes away is only
    /// answered, since it may go with its folder.
    fn known_file(&mut self, entry: &'a Agreed) -> Option<Do> {
        let facts = self.facts;
        let id = entry.id.as_str();
        if (facts.busy)(id) {
            return None;
        }
        // An entry that became another kind of thing in Drive goes, and comes as what it is now.
        let there = match facts.view.find(id) {
            Where::In(now, _) | Where::Away(now) if Kind::from(&now.sort) != entry.sort => {
                Where::Gone
            }
            there => there,
        };
        let changed = |now: &Entry| now.revision != entry.revision;
        let (remote, parent) = match &there {
            Where::Gone => (None, None),
            Where::Away(now) => (Some(*now), None),
            Where::In(now, parent) => (Some(*now), Some(*parent)),
        };
        // What stands for a file under a name of its own is never the file, whatever somebody writes into it.
        let is_named = entry.form == Form::Named;
        let may = May {
            edit: remote.is_some_and(|now| now.rights.edit)
                && entry.sort == Kind::File
                && !is_named,
            trash: remote.is_some_and(|now| now.rights.trash),
            add: false,
            locked: remote.is_some_and(|now| now.rights.locked),
        };
        let want = remote.map_or(Want::Bytes, |now| self.want(now));

        let Some((at, node)) = self.node(id) else {
            if facts.found.hidden.contains(id) {
                let folder = facts.view.find(&entry.parent);
                if remote.is_none() || (entry.parent != TOP && matches!(folder, Where::Gone)) {
                    // Whatever it is called next, it is a new file. So is all that is in a folder that is gone from
                    // Drive, which waits for this one to leave it.
                    self.plan.acts.push(Act::Forget { id: id.into() });
                    return Some(Do::Forget);
                }
                self.trouble(self.path_of(id), Some(id), Why::Renamed);
                return None;
            }
            // It may be in the folder that could not be read.
            if !facts.unread.is_empty() {
                return None;
            }
            if let Some(wake) = self.patience.missed(&entry.id, facts.now) {
                self.wake(wake);
                return None;
            }
            if remote.is_some_and(|now| now.kept_there.is_some()) {
                // It could not be here any more in any case.
                self.plan.acts.push(Act::Forget { id: id.into() });
                return Some(Do::Forget);
            }
            let there = match (remote, parent) {
                (Some(now), Some(parent)) => {
                    let shifted = parent != entry.parent || now.name != entry.name;
                    There::Here(changed(now) || shifted)
                }
                (Some(now), None) => There::Away(changed(now)),
                _ => There::Gone,
            };
            let done = decide(true, Here::Gone, there, may, want);
            if done == Do::TrashThere && entry.is_only_a_name() && !(facts.in_bin)(entry) {
                let path = self.path_of(id);
                self.plan.acts.push(Act::TakenOut {
                    id: id.into(),
                    path,
                });
                return Some(Do::StandIn);
            }
            match done {
                Do::Forget => self.plan.acts.push(Act::Forget { id: id.into() }),
                // It is not here, and where it is now nothing comes from.
                Do::Take | Do::StandIn
                    if entry.form.is_stand_in()
                        // What stood for it took nothing with it. It comes as one that was never here.
                        || remote.is_some_and(|now| self.passes_over(now))
                        || parent.is_some_and(|parent| self.is_kept_out_there(parent)) =>
                {
                    self.plan.acts.push(Act::Forget { id: id.into() });
                }
                Do::Take | Do::StandIn => {
                    let now = remote.expect("it is there");
                    self.comes(now, parent.expect("it belongs here"), want);
                }
                _ => {}
            }
            return Some(done);
        };

        let here = self.state(entry, node, at)?;
        if let Some(now) = remote
            && now.kept_there.is_some()
            && parent.is_some()
        {
            if here == Here::Same {
                self.plan.acts.push(Act::RemoveProtected { id: id.into() });
                return None;
            }
            if here == Here::StandIn {
                self.plan.acts.push(Act::Drop { id: id.into() });
                return Some(Do::Drop);
            }
            // It stays here until the person puts it somewhere else. The folder it is in stays with it, as a new one
            // where it is gone from Drive.
            self.trouble(node.path.clone(), Some(id), Why::ChangedAndProtected);
            return Some(Do::Release);
        }
        if let (Some(now), Some(parent)) = (remote, parent) {
            let Some(here_in) = self.folder_of(node) else {
                if self.is_kept_out(node) {
                    // It is where nothing goes to Drive from. There it stays where it was, as it was.
                    self.trouble(node.path.clone(), Some(id), Why::Ignored);
                    return Some(Do::Nothing);
                }
                return None;
            };
            let gone = here_in != TOP && !matches!(facts.view.find(here_in), Where::In(..));
            if gone && self.passes_over(now) {
                // Neither side has a place for it: under Drive's name it would be passed over here. It is a new file,
                // and what only stands for one is none.
                let id = id.into();
                let (act, done) = match here {
                    Here::StandIn => (Act::Drop { id }, Do::Drop),
                    _ => (Act::Forget { id }, Do::Release),
                };
                self.plan.acts.push(act);
                return Some(done);
            }
            if self.shifted(entry, now, at, node, here_in, parent) {
                return None;
            }
            let read_only = entry.sort == Kind::File && !now.rights.edit && !is_named;
            if matches!(here, Here::Same | Here::StandIn)
                && now.revision == entry.revision
                && entry.read_only != read_only
            {
                self.plan.acts.push(Act::ReadOnly {
                    id: id.into(),
                    read_only,
                });
                return None;
            }
        }
        if remote.is_some_and(changed) && (facts.sent)(id) && here != Here::StandIn {
            // Whether that change is this computer's own. The upload knows.
            self.plan.acts.push(Act::Give { id: id.into() });
            return None;
        }
        let there = match (remote, parent) {
            (Some(now), Some(_)) => There::Here(changed(now)),
            (Some(now), None) => There::Away(changed(now)),
            _ => There::Gone,
        };
        let mut done = decide(true, here, there, may, want);
        if done == Do::Nothing && node.seen.away && !self.stands_as_agreed(entry, node) {
            done = Do::StandIn;
        }
        if is_named && here == Here::Changed && !matches!(there, There::Gone) {
            // Somebody wrote into it, which is their own work and nothing for Drive's file.
            done = Do::StepAside;
        }
        let act = |act: Act, plan: &mut Plan| plan.acts.push(act);
        match done {
            Do::Take => {
                let name = match is_named {
                    // The file comes beside what stands for it, which goes then.
                    true => self.free((&entry.name, false), None, node.parent, None).0,
                    false => entry.here.clone(),
                };
                act(
                    Act::Take {
                        id: id.into(),
                        name,
                    },
                    &mut self.plan,
                );
            }
            Do::StandIn => act(Act::Renew { id: id.into() }, &mut self.plan),
            Do::Free => {
                self.freed += 1;
                if self.freed <= FREED_AT_ONCE {
                    let ending = (!facts.in_place).then_some(link::IN_DRIVE);
                    let name = self
                        .free((&entry.name, false), ending, node.parent, Some(at))
                        .0;
                    act(
                        Act::Free {
                            id: id.into(),
                            name,
                        },
                        &mut self.plan,
                    );
                }
            }
            Do::Drop => act(Act::Drop { id: id.into() }, &mut self.plan),
            Do::Give => act(Act::Give { id: id.into() }, &mut self.plan),
            Do::Meet => act(
                Act::Meet {
                    id: id.into(),
                    node: at,
                },
                &mut self.plan,
            ),
            Do::StepAside => act(Act::StepAside { id: id.into() }, &mut self.plan),
            Do::Release => act(Act::Forget { id: id.into() }, &mut self.plan),
            Do::WaitForLock => self.trouble(node.path.clone(), Some(id), Why::Locked),
            _ => {}
        }
        Some(done)
    }

    /// Whether a file of the system's own stands for the very version that both agreed on.
    fn stands_as_agreed(&self, entry: &Agreed, node: &Node) -> bool {
        let is_same = node.seen == entry.seen && entry.form == Form::InPlace;
        let says = || (self.facts.leads_to)(node);
        is_same || says() == Some((entry.id.clone(), Some(entry.revision)))
    }

    /// How a file here stands to what was agreed on. None while it is written, or has to be read first.
    fn state(&mut self, entry: &Agreed, node: &'a Node, at: usize) -> Option<Here> {
        let id = || entry.id.clone();
        if node.seen.away {
            // It says itself what it stands for. Nothing of it is read.
            let is_same = node.seen == entry.seen && entry.form == Form::InPlace;
            if !is_same && self.stands_as_agreed(entry, node) {
                self.plan.acts.push(Act::Touched { id: id() });
            }
            return Some(Here::StandIn);
        }
        let agreed = if entry.form.is_stand_in() {
            Here::StandIn
        } else {
            Here::Same
        };
        if node.seen == entry.seen {
            return Some(agreed);
        }
        match (self.facts.hash)(node) {
            Some(hash) if hash == entry.sha256 => {
                self.plan.acts.push(Act::Touched { id: id() });
                Some(agreed)
            }
            Some(_) if entry.form == Form::InPlace && is_filled(&entry.seen, &node.seen) => {
                self.plan.acts.push(Act::Arrived { id: id(), node: at });
                None
            }
            Some(_) => Some(Here::Changed),
            None => {
                self.examine(node, at);
                None
            }
        }
    }
    fn examine(&mut self, node: &Node, at: usize) {
        match self.patience.rested(node, self.facts.now) {
            Some(wake) => self.wake(wake),
            None if (self.facts.busy)(&node.path) => {}
            None => self.plan.acts.push(Act::Examine { node: at }),
        }
    }

    /// Plans for an entry that moved or was renamed. Answers whether it did.
    fn shifted(
        &mut self,
        entry: &Agreed,
        now: &Entry,
        at: usize,
        node: &Node,
        here_in: &str,
        there_in: &str,
    ) -> bool {
        let facts = self.facts;
        let ending = entry.ending();
        let place = entry.parent == TOP;
        let moved_here = here_in != entry.parent || node.name != entry.here;
        let moved_there = there_in != entry.parent || now.name != entry.name;
        if !moved_here && !moved_there && !entry.numbered {
            return false;
        }
        let equal =
            here_in == there_in && name_there(&node.name, ending) == names::composed(&now.name);
        let may_name = now.rights.edit && entry.id != MINE;
        let into = match facts.view.find(here_in) {
            Where::In(folder, _) | Where::Away(folder) => folder.rights.add,
            Where::Gone => false,
        };
        let may = !now.rights.locked
            && !facts.not_shifted.contains(&entry.id)
            && (node.name == entry.here || may_name)
            && (here_in == entry.parent || (now.rights.shift && into && !place));
        match shift(moved_here, moved_there, equal, may) {
            Shift::There => self.plan.acts.push(Act::ShiftThere {
                id: entry.id.clone(),
            }),
            Shift::Agreed => self.plan.acts.push(Act::AgreeShift {
                id: entry.id.clone(),
                numbered: lacks_ending(&node.name, ending),
            }),
            Shift::Here | Shift::Nothing => {
                let folder = if there_in == TOP {
                    None
                } else {
                    let Some((folder, _)) = self.node(there_in) else {
                        if self.is_kept_out_there(there_in) {
                            // It stays where it is, in step with the one in Drive.
                            self.trouble(node.path.clone(), Some(&entry.id), Why::Ignored);
                            return false;
                        }
                        self.wanted.insert(there_in.to_owned());
                        // Where that folder cannot be here for now, what is in the file goes both ways where it is.
                        return !(facts.waits)(there_in);
                    };
                    Some(folder)
                };
                if self.passes_over(now) {
                    // Under that name it would be passed over here. It keeps the one it has.
                    self.trouble(node.path.clone(), Some(&entry.id), Why::TemporaryName);
                    return false;
                }
                let (name, numbered) = self.free(called(now), ending, folder, Some(at));
                if name == node.name && here_in == there_in {
                    if !moved_here && !moved_there {
                        return false;
                    }
                    self.plan.acts.push(Act::AgreeShift {
                        id: entry.id.clone(),
                        numbered,
                    });
                } else {
                    self.plan.acts.push(Act::ShiftHere {
                        id: entry.id.clone(),
                        name,
                        numbered,
                    });
                }
            }
        }
        true
    }

    fn known_folders(&mut self) {
        let facts = self.facts;
        let mut entries: Vec<&Agreed> = facts
            .known
            .values()
            .filter(|entry| entry.sort == Kind::Folder)
            .collect();
        entries.sort_unstable_by(|one, other| one.id.cmp(&other.id));
        for entry in entries {
            if (facts.busy)(&entry.id) {
                continue;
            }
            if let Some((_, node)) = self.node(&entry.id)
                && node.seen.identity != entry.seen.identity
            {
                // Another folder of the same name in its place. It stands for the one in Drive now.
                let id = entry.id.clone();
                self.plan.acts.push(Act::Touched { id });
            }
            let there = facts.view.find(&entry.id);
            if let (Some((at, node)), Where::In(now, parent)) = (self.node(&entry.id), &there)
                && now.sort == Sort::Folder
            {
                match self.folder_of(node) {
                    Some(here_in) => drop(self.shifted(entry, now, at, node, here_in, parent)),
                    None if self.is_kept_out(node) => {
                        self.trouble(node.path.clone(), Some(&entry.id), Why::Ignored);
                    }
                    None => {}
                }
            }
        }
    }

    fn folder_here(&mut self, entry: &Entry, parent: &str) {
        let folder = match parent {
            TOP => None,
            parent => match self.node(parent) {
                Some((at, _)) => Some(at),
                None => return,
            },
        };
        let (name, _) = self.free(called(entry), None, folder, None);
        self.plan.acts.push(Act::MakeFolderHere {
            id: entry.id.clone(),
            name,
        });
    }
    /// Something of Drive's that is not here yet: its bytes, or what stands for them.
    fn comes(&mut self, entry: &Entry, parent: &str, want: Want) {
        let Some((folder, _)) = self.node(parent) else {
            return;
        };
        let stands = want != Want::Bytes;
        let ending = match entry.sort {
            Sort::Document(_) => Some(link::ENDING),
            _ => (stands && !self.facts.in_place).then_some(link::IN_DRIVE),
        };
        let (name, _) = self.free(called(entry), ending, Some(folder), None);
        let id = entry.id.clone();
        self.plan.acts.push(if stands {
            Act::StandIn { id, name }
        } else {
            Act::Take { id, name }
        });
    }
}

/// Whether a file that stood for another is that one now: a program opened it, and nobody wrote into it since.
fn is_filled(stood: &Seen, now: &Seen) -> bool {
    let of = |seen: &Seen| (seen.kind, seen.size, seen.modified, seen.identity);
    of(stood) == of(now)
}

/// What an entry is called in Drive, and whether it is a folder.
fn called(entry: &Entry) -> (&str, bool) {
    (&entry.name, entry.sort == Sort::Folder)
}
fn with_ending(name: &str, ending: Option<&str>) -> String {
    match ending {
        Some(ending) => format!("{name}.{ending}"),
        None => name.to_owned(),
    }
}
/// What an entry of Drive is called here, before anything else has that name. A document's link has its own ending.
pub fn name_here(entry: &Entry, system: System) -> String {
    let ending = matches!(entry.sort, Sort::Document(_)).then_some(link::ENDING);
    names::encode(&with_ending(&entry.name, ending), system)
}
/// What an entry with this name in Drive is called here, where its name here has this ending.
pub fn name_with(name: &str, ending: Option<&str>, system: System) -> String {
    names::encode(&with_ending(name, ending), system)
}
/// What lost its ending here is given it again: without it nothing opens it.
pub fn lacks_ending(here: &str, ending: Option<&str>) -> bool {
    ending.is_some_and(|ending| link::without(here, ending).is_none())
}
/// What a name here is in Drive, for an entry that is there.
pub fn name_there(here: &str, ending: Option<&str>) -> String {
    let own = ending.and_then(|ending| link::without(here, ending));
    names::composed(names::decode(own.unwrap_or(here)).trim())
}
