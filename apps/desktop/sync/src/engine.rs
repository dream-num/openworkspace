//! The engine: it looks at both sides, plans, and carries the plan out. It has no thread and no clock of its own, and
//! nothing in it depends on when it is called: a call that comes too often finds nothing to do, and one that comes
//! after a break at any step finds out from both sides what is left to do.
//!
//! `step` does what takes a moment and lines up the jobs that take longer. Whoever drives the engine runs those with a
//! `Carrier` (`run.rs`) and hands each outcome back to `finish`.

use crate::{
    act::Next,
    carry::{Carrier, Job, Outcome, lock},
    files::{Files, Kind, Seen},
    folder::write_mark,
    ignore::{self, Rules},
    known::{Agreed, Choice, Fault, Folder, Form, Going, Happened, Known, TOP, What},
    link::DocumentLink,
    names::HOLD,
    pace::Limits,
    plan::{Act, Facts, Named, Patience, Plan, plan},
    remote::{Entry, Id, MINE, Remote, Sort},
    report::{
        Answer, Conflict, Left, Moving, Passed, Question, State, Status, TakenOut, Trouble, Weight,
        Why,
    },
    stand::{Amount, Wishes, is_in},
    sums::Blocks,
    tree::{Found, Inner, Node, Nodes, Tree, identify, is_same, on_disk},
    view::View,
};
use ows_client::CallError;
use std::{
    cell::{OnceCell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    io,
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
};

/// Milliseconds since 1970.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// How often a synced folder that is not there is looked for.
const FOLDER_AGAIN_MS: i64 = 10_000;
/// More entries than this that changed in Drive are read as a whole.
const SINGLE_READS: usize = 20;
/// A file of this size takes a while, whatever the network. The first ones of a file's parts are this large too.
pub const LARGE: u64 = 8 * 1024 * 1024;
/// So many large files are on their way at once. The others who carry bytes are there for small ones, which people
/// wait for.
const LARGE_AT_ONCE: usize = 3;
/// So many of what stands for a file are made before the disk is waited for.
const TOGETHER: usize = 200;
/// How many files that came or went are remembered until the client ends.
const MOST_PASSED: usize = 100;
/// The blocks of this many files that were read are kept until it is clear what becomes of them.
const MOST_SUMS: usize = 200;

/// The words that become names of files and folders, in the person's language.
#[derive(Clone, Debug)]
pub struct Words {
    /// The person's own Drive, as a folder.
    pub my_files: String,
    /// What a copy after a conflict adds to its name: ` (Ada's conflicted copy {date})`.
    pub conflict: String,
    /// The same for a changed file that can only be read in Drive: ` (Ada's copy {date})`.
    pub copy: String,
}

pub struct Engine {
    pub(crate) files: Arc<dyn Files>,
    pub(crate) remote: Arc<dyn Remote>,
    pub(crate) carrier: Carrier,
    pub(crate) root: PathBuf,
    pub(crate) mark: String,
    pub(crate) known: Known,
    pub(crate) words: Words,
    pub(crate) clock: Clock,
    pub(crate) places: Vec<Id>,
    /// Folders in these that the person does not want here.
    without: Vec<Id>,
    /// Which files are always here and which come when they are opened. The nearest answer counts, from the entry itself
    /// upwards, and without one all of them are here.
    pub(crate) choices: BTreeMap<Id, Choice>,
    /// Files whose space the person wants free, until it is.
    pub(crate) freeing: BTreeSet<Id>,
    /// Folders and files whose space was asked for since the last look at the disk. The system itself brings bytes
    /// here, of which the engine hears later.
    pub(crate) emptying: Vec<Id>,
    /// Files that somebody opened, until their bytes are here.
    pub(crate) opened: HashSet<Id>,
    /// What is here of each folder that is kept, as of the last look.
    pub(crate) amounts: HashMap<Id, Amount>,
    /// What of Drive is to be here and is not yet, with its size.
    pub(crate) coming: Vec<(Id, u64)>,
    /// What the system would not show as being in step. It is asked again when everything is looked at.
    pub(crate) unmarked: HashSet<Id>,
    /// The person chose something, or opened a file, since the last step.
    pub(crate) wished: bool,
    pub(crate) my_files: String,
    /// What the person keeps out by name.
    ignored: Vec<String>,
    rules: Rules,
    limits: Limits,
    paused: bool,
    /// When the pause ends by itself.
    paused_until: Option<i64>,

    pub(crate) tree: Tree,
    /// Where the folders both agreed on were at the last look, and the small files that stand for others.
    pub(crate) folders: HashMap<Id, Inner>,
    /// What to look at again here: everything at first.
    dirty: Option<BTreeSet<Inner>>,
    /// Drive's entries, as they were last read.
    pub(crate) all: HashMap<Id, Entry>,
    /// Which of them to read again: everything at first, and whenever something may have been missed.
    stale: Option<BTreeSet<Id>>,
    pub(crate) hashes: HashMap<Known2, String>,
    pub(crate) patience: Patience,
    pub(crate) later: HashMap<String, Later>,
    /// What is on its way, with its size and whether it goes up. Nothing goes where a file is only read.
    busy: HashMap<String, (u64, Option<bool>)>,
    /// New files that are on their way under the name they had before. They do not set out a second time.
    followed: HashSet<Inner>,
    queue: VecDeque<Job>,
    /// Uploads that began, by the id or the path of what they carry.
    pub(crate) going: HashMap<String, Going>,
    pub(crate) agreed_to_go: HashSet<Id>,
    pub(crate) not_shifted: HashSet<Id>,
    /// The blocks of files that were read, by the hash of the whole.
    pub(crate) sums: HashMap<String, Arc<Blocks>>,
    /// Files that both sides changed and that nobody has decided about.
    pub(crate) conflicts: Vec<Conflict>,
    /// Those of them where both versions are still here.
    pub(crate) open_conflicts: Vec<Conflict>,
    /// What Drive keeps though what stood for it was taken out of the folder.
    pub(crate) taken_out: Vec<TakenOut>,
    /// Those of them that the person wants in Drive's bin, until they are there.
    to_bin: Vec<TakenOut>,
    /// What came and went since the start, the newest first.
    passed: VecDeque<Passed>,
    /// How many files came and went since the start.
    carried: u64,
    /// When the versions that were put by were last looked through.
    pub(crate) looked_through: Option<i64>,
    /// The largest file the workspace takes, once it refused one.
    pub(crate) largest: Option<u64>,
    /// When to look at what a break may have left. None once nothing is left.
    pub(crate) mend_at: Option<i64>,
    /// What a break left and could not be mended yet. Nothing else happens to these.
    pub(crate) unmended: HashSet<Id>,

    state: State,
    question: Option<Question>,
    asked: Vec<Id>,
    troubles: Vec<Trouble>,
    waiting: usize,
}

/// What a hash is of: a file the system tells from others by what it is, or else by its path.
pub(crate) type Known2 = (Option<Inner>, Seen);
pub(crate) fn hashed(path: &str, seen: &Seen) -> Known2 {
    (seen.identity.is_none().then(|| path.to_owned()), *seen)
}

/// Something that did not go. It is tried again at a time, or once something about it changed.
pub(crate) struct Later {
    pub until: i64,
    pub tries: u32,
    pub trouble: Trouble,
    pub here: Option<Seen>,
    pub there: Option<Entry>,
}

/// When to call `step` again, without anything happening before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// At once: this step made another one possible.
    pub again: bool,
    pub wake_ms: Option<i64>,
}

pub struct Options {
    pub files: Arc<dyn Files>,
    pub remote: Arc<dyn Remote>,
    pub known: Known,
    pub words: Words,
    pub clock: Clock,
}

impl Engine {
    /// Goes on with the folder that was synced before. None where there is none.
    pub fn open(options: Options) -> Result<Option<Self>, Fault> {
        let Options {
            files,
            remote,
            known,
            words,
            clock,
        } = options;
        let Some(folder) = known.setting::<Folder>("folder")? else {
            return Ok(None);
        };
        let root = PathBuf::from(folder.path);
        let carrier = Carrier::new(files.clone(), remote.clone(), root.clone());
        let limits: Limits = known.setting("limits")?.unwrap_or_default();
        carrier.pace.limit(limits);
        let ignored: Vec<String> = known.setting("ignored")?.unwrap_or_default();
        Ok(Some(Self {
            carrier,
            rules: Rules::new(&ignored, files.system()),
            ignored,
            limits,
            without: known.setting("without")?.unwrap_or_default(),
            choices: known.setting("choices")?.unwrap_or_default(),
            freeing: known.setting("freeing")?.unwrap_or_default(),
            emptying: vec![],
            opened: HashSet::new(),
            amounts: HashMap::new(),
            coming: vec![],
            unmarked: HashSet::new(),
            wished: false,
            conflicts: known.setting("conflicts")?.unwrap_or_default(),
            open_conflicts: vec![],
            taken_out: known.setting("taken out")?.unwrap_or_default(),
            to_bin: vec![],
            paused_until: known.setting("paused until")?.unwrap_or_default(),
            files,
            remote,
            tree: Tree::new(root.clone()),
            root,
            mark: folder.mark,
            places: known.setting("places")?.unwrap_or_default(),
            my_files: known
                .setting("my files")?
                .unwrap_or_else(|| words.my_files.clone()),
            paused: known.setting("paused")?.unwrap_or_default(),
            agreed_to_go: known.setting("agreed to go")?.unwrap_or_default(),
            going: known.goings()?,
            folders: HashMap::new(),
            known,
            words,
            clock,
            dirty: None,
            all: HashMap::new(),
            stale: None,
            hashes: HashMap::new(),
            patience: Patience::default(),
            later: HashMap::new(),
            busy: HashMap::new(),
            sums: HashMap::new(),
            passed: VecDeque::new(),
            carried: 0,
            looked_through: None,
            followed: HashSet::new(),
            queue: VecDeque::new(),
            not_shifted: HashSet::new(),
            largest: None,
            mend_at: Some(0),
            unmended: HashSet::new(),
            state: State::default(),
            question: None,
            asked: vec![],
            troubles: vec![],
            waiting: 0,
        }))
    }

    pub fn carrier(&self) -> Carrier {
        self.carrier.clone()
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn places(&self) -> &[Id] {
        &self.places
    }
    pub fn without(&self) -> &[Id] {
        &self.without
    }
    pub fn ignored(&self) -> &[String] {
        &self.ignored
    }
    pub fn limits(&self) -> Limits {
        self.limits
    }
    pub fn passed(&self) -> &VecDeque<Passed> {
        &self.passed
    }
    /// How many files came and went since the start.
    pub fn carried(&self) -> u64 {
        self.carried
    }
    /// What an entry is called in Drive, as far as that is known.
    pub fn name_of(&self, id: &str) -> String {
        if id == MINE {
            return self.my_files.clone();
        }
        let there = self.all.get(id).map(|entry| &entry.name);
        let here = || self.known.entries().get(id).map(|entry| &entry.name);
        there.or_else(here).cloned().unwrap_or_default()
    }
    pub fn known(&self) -> &Known {
        &self.known
    }
    /// Writes down something that only the client's own surroundings need.
    pub(crate) fn remember(
        &mut self,
        name: &str,
        what: &impl serde::Serialize,
    ) -> Result<(), Fault> {
        self.known.set(name, what)
    }
    /// Forgets everything but the store, as the end of the client and its next start do.
    pub fn again(self) -> Result<Option<Self>, Fault> {
        let Carrier {
            halted,
            pace,
            nearby,
            ..
        } = self.carrier;
        let engine = Self::open(Options {
            files: self.files,
            remote: self.remote,
            known: self.known.again()?,
            words: self.words,
            clock: self.clock,
        })?;
        Ok(engine.map(|mut engine| {
            (engine.carrier.halted, engine.carrier.pace) = (halted, pace);
            engine.carrier.nearby = nearby;
            engine
        }))
    }
    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
    }

    // What the person chooses.

    pub fn keep(&mut self, id: &str) -> Result<(), Fault> {
        if !self.places.iter().any(|place| place == id) {
            let mut places = self.places.clone();
            places.push(id.to_owned());
            self.known.set("places", &places)?;
            self.places = places;
        }
        self.wanted_again(|other| other == id)
    }
    /// What went away before is wanted again, and none of these is left out any more.
    fn wanted_again(&mut self, is_wanted: impl Fn(&str) -> bool) -> Result<(), Fault> {
        if self.without.iter().any(|id| is_wanted(id)) {
            let still = self.without.iter().filter(|id| !is_wanted(id));
            let without: Vec<Id> = still.cloned().collect();
            self.known.set("without", &without)?;
            self.without = without;
        }
        self.agreed_to_go.clear();
        self.known.set("agreed to go", &self.agreed_to_go)
    }

    /// Leaves a folder out of the one it is in. What is in Drive goes to this computer's trash, as with `leave`.
    pub fn leave_out(&mut self, id: &str) -> Result<(), Fault> {
        if !self.without.iter().any(|other| other == id) {
            let mut without = self.without.clone();
            without.push(id.to_owned());
            self.known.set("without", &without)?;
            self.without = without;
        }
        self.all_goes(id)
    }
    /// Takes a folder in again that was left out.
    pub fn take_in(&mut self, id: &str) -> Result<(), Fault> {
        self.wanted_again(|other| other == id)
    }

    /// Keeps out what these rules are about, from now on. What both sides have goes on.
    pub fn ignore(&mut self, rules: &[String]) -> Result<(), Fault> {
        let mut tidy: Vec<String> = rules.iter().filter_map(|rule| ignore::tidy(rule)).collect();
        let mut seen = HashSet::new();
        tidy.retain(|rule| seen.insert(rule.clone()));
        self.known.set("ignored", &tidy)?;
        self.rules = Rules::new(&tidy, self.files.system());
        self.ignored = tidy;
        Ok(())
    }

    pub fn limit(&mut self, limits: Limits) -> Result<(), Fault> {
        self.carrier.pace.limit(limits);
        self.limits = limits;
        self.known.set("limits", &limits)
    }

    /// Stops keeping a folder here. What is in Drive goes to this computer's trash; what is not stays until it is.
    pub fn leave(&mut self, id: &str) -> Result<(), Fault> {
        let places: Vec<Id> = self.places.iter().filter(|p| *p != id).cloned().collect();
        self.known.set("places", &places)?;
        self.places = places;
        // What was left out of it is no wish for the next time.
        let mut without = self.without.clone();
        without.retain(|out| !self.is_within(out, id));
        if without != self.without {
            self.known.set("without", &without)?;
            self.without = without;
        }
        self.unchoose(id)?;
        self.all_goes(id)
    }
    /// Whether an entry of Drive is in this folder, however deep.
    pub(crate) fn is_within(&self, id: &str, folder: &str) -> bool {
        is_in(&self.all, id, folder)
    }
    /// The person agrees that an entry goes from this computer, with all that is in it.
    fn all_goes(&mut self, id: &str) -> Result<(), Fault> {
        let mut goes = vec![id.to_owned()];
        let mut at = 0;
        while at < goes.len() {
            let inside = self.known.entries().values();
            let inside: Vec<Id> = inside
                .filter(|entry| entry.parent == goes[at])
                .map(|entry| entry.id.clone())
                .collect();
            goes.extend(inside);
            at += 1;
        }
        self.agree_to_go(goes)
    }
    fn agree_to_go(&mut self, ids: Vec<Id>) -> Result<(), Fault> {
        self.agreed_to_go.extend(ids);
        self.known.set("agreed to go", &self.agreed_to_go)
    }

    pub fn pause(&mut self, paused: bool) -> Result<(), Fault> {
        self.pause_until(paused, None)
    }
    /// Pauses, and goes on by itself at this time where there is one.
    pub fn pause_until(&mut self, paused: bool, until: Option<i64>) -> Result<(), Fault> {
        let until = until.filter(|_| paused);
        self.known.set("paused until", &until)?;
        self.known.set("paused", &paused)?;
        (self.paused, self.paused_until) = (paused, until);
        Ok(())
    }

    pub fn answer(&mut self, answer: Answer) -> Result<(), Fault> {
        let asked = std::mem::take(&mut self.asked);
        match (self.question.take(), answer) {
            (Some(Question::PlaceGoneHere { id, .. }), answer) => {
                self.known.forget(&asked)?;
                if answer == Answer::Go {
                    let places: Vec<Id> =
                        self.places.iter().filter(|p| **p != id).cloned().collect();
                    self.known.set("places", &places)?;
                    self.places = places;
                }
            }
            (Some(Question::FolderGone), Answer::Back) => {
                let made = match self.files.make_folder(&self.root) {
                    Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
                    _ => write_mark(self.files.as_ref(), &self.root),
                };
                let Ok(mark) = made else { return Ok(()) };
                // Nothing of it is here any more, and that is no wish to remove it from Drive.
                self.known.forget(&[TOP.to_owned()])?;
                self.set_folder(mark)?;
            }
            (Some(Question::FolderGone) | None, _) => {}
            (Some(_), Answer::Go) => self.agree_to_go(asked)?,
            (Some(_), Answer::Back) => self.known.forget(&asked)?,
        }
        self.look_at_everything();
        Ok(())
    }
    /// Whether what Drive kept goes to its bin too, after what stood for it here was taken out of the folder.
    pub fn answer_taken_out(&mut self, to_bin: bool) -> Result<(), Fault> {
        if to_bin {
            self.to_bin = self.still_taken_out().cloned().collect();
        }
        self.taken_out.clear();
        self.known.set("taken out", &self.taken_out)?;
        self.look_at_everything();
        Ok(())
    }
    /// Those that are still in Drive, and that nobody opened here since.
    pub(crate) fn still_taken_out(&self) -> impl Iterator<Item = &TakenOut> {
        self.taken_out.iter().filter(|one| {
            let here = self.known.entries().get(&one.id);
            let there = self.all.get(&one.id);
            here.is_none_or(Agreed::is_only_a_name) && there.is_none_or(|there| !there.trashed)
        })
    }
    fn bin_there(&mut self) -> Result<(), Stop> {
        while let Some(one) = self.to_bin.first().cloned() {
            let there = self.all.get(&one.id);
            if there.is_some_and(|there| !there.trashed) {
                match self.remote.trash(&one.id) {
                    Ok(()) => {
                        if let Some(entry) = self.all.get_mut(&one.id) {
                            entry.trashed = true;
                        }
                        self.note(What::TrashedThere, &one.path)?;
                    }
                    Err(error) => {
                        let why = self.refused(error)?;
                        self.changed_there(Some(&one.id));
                        self.wait(&one.id, &one.path, Some(&one.id), why, None);
                    }
                }
            }
            self.to_bin.remove(0);
        }
        Ok(())
    }

    /// Tries everything again that did not go, now.
    pub fn try_again(&mut self) {
        self.later.clear();
        self.mend_at = self.mend_at.map(|_| 0);
        self.not_shifted.clear();
        self.largest = None;
        self.look_at_everything();
    }

    // What happens.

    pub fn look_at_everything(&mut self) {
        self.unmarked.clear();
        self.dirty = None;
        self.stale = None;
    }
    /// Something happened at these paths of the disk. None where the system lost count.
    pub fn changed_here(&mut self, paths: Option<&[PathBuf]>) {
        let Some(paths) = paths else {
            self.dirty = None;
            return;
        };
        for path in paths {
            let Ok(inner) = path.strip_prefix(&self.root) else {
                continue;
            };
            let names: Option<Vec<&str>> = inner
                .components()
                .map(|name| name.as_os_str().to_str())
                .collect();
            match names {
                Some(names) if names.first() == Some(&HOLD) => {}
                Some(names) => self.touched(&names.join("/")),
                None => self.dirty = None,
            }
        }
    }
    pub(crate) fn touched(&mut self, path: &str) {
        if let Some(dirty) = &mut self.dirty {
            dirty.insert(path.to_owned());
        }
    }
    /// An entry changed in Drive. None where it may be any, or more than one.
    pub fn changed_there(&mut self, id: Option<&str>) {
        match (id, &mut self.stale) {
            (Some(id), Some(stale)) => drop(stale.insert(id.to_owned())),
            (None, _) => self.stale = None,
            _ => {}
        }
    }

    /// Whether `step` would do anything that `finish` does not.
    pub fn has_news(&self) -> bool {
        let none = |news: &Option<BTreeSet<String>>| news.as_ref().is_some_and(BTreeSet::is_empty);
        self.wished || !(none(&self.dirty) && none(&self.stale))
    }

    // One step.

    pub fn step(&mut self) -> Step {
        self.wished = false;
        match self.stepped() {
            Ok(step) => step,
            Err(stop) => {
                self.queue.clear();
                self.state = stop.0;
                stop.1
            }
        }
    }

    fn stepped(&mut self) -> Result<Step, Stop> {
        if self.paused {
            let until = self.paused_until;
            if until.is_none_or(|until| until > self.now()) {
                let step = Step {
                    again: false,
                    wake_ms: until,
                };
                return Err(Stop(State::Paused, step));
            }
            self.pause(false)?;
            self.carrier.halted.store(false, Ordering::Relaxed);
            self.look_at_everything();
        }
        if !self.folder_is_there() {
            self.question = Some(Question::FolderGone);
            self.asked.clear();
            self.dirty = None;
            let state = State::Asking(Question::FolderGone);
            return Err(Stop(state, self.wake_in(FOLDER_AGAIN_MS)));
        }
        if self.mend_at.is_some_and(|at| at <= self.now()) {
            self.mend_at = None;
            self.mend()?;
        }
        self.read_drive()?;
        self.read_here();
        self.plan_and_act()
    }

    fn wake_in(&self, wait: i64) -> Step {
        Step {
            again: false,
            wake_ms: Some(self.now() + wait),
        }
    }

    fn read_drive(&mut self) -> Result<(), Stop> {
        if self
            .stale
            .as_ref()
            .is_some_and(|stale| stale.len() > SINGLE_READS)
        {
            self.stale = None;
        }
        if let Some(stale) = &self.stale {
            for id in stale.clone() {
                let entry = self.remote.one(&id).map_err(|error| self.broken(error))?;
                let whole = match entry {
                    Some(entry) => {
                        // A folder brings entries that no event names, and one in an unknown folder brings that one.
                        let known = self.all.get(&id);
                        let stranger = entry
                            .parent
                            .as_ref()
                            .is_some_and(|parent| parent != MINE && !self.all.contains_key(parent));
                        let folder = entry.sort == Sort::Folder
                            && known.is_none_or(|known| {
                                (known.trashed, &known.parent, known.rights)
                                    != (entry.trashed, &entry.parent, entry.rights)
                            });
                        self.all.insert(id.clone(), entry);
                        stranger || folder
                    }
                    None => self
                        .all
                        .remove(&id)
                        .is_some_and(|gone| gone.sort == Sort::Folder),
                };
                if whole {
                    self.stale = None;
                    break;
                }
                if let Some(stale) = &mut self.stale {
                    stale.remove(&id);
                }
            }
        }
        if self.stale.is_none() {
            let entries = self.remote.list().map_err(|error| self.broken(error))?;
            self.all = entries
                .into_iter()
                .map(|entry| (entry.id.clone(), entry))
                .collect();
            self.stale = Some(BTreeSet::new());
        }
        Ok(())
    }

    /// Why Drive cannot be asked now. Whatever was on its way there may have arrived or not, so all of it is read
    /// again before anything else is done.
    pub(crate) fn broken(&mut self, error: CallError) -> Stop {
        self.stale = None;
        let state = match error {
            CallError::SignedOut => return Stop::at(State::SignedOut),
            CallError::Offline => State::Offline,
            error => State::Stuck(error.to_string()),
        };
        Stop(state, self.wake_in(30_000))
    }

    fn read_here(&mut self) {
        match self.dirty.take() {
            Some(changed) => self.tree.look_again(self.files.as_ref(), &changed),
            None => self.tree.walk(self.files.as_ref()),
        }
        self.dirty = Some(BTreeSet::new());
    }

    fn plan_and_act(&mut self) -> Result<Step, Stop> {
        let nodes = self.tree.nodes();
        let (address, files, root) = (self.remote.address(), self.files.clone(), self.root.clone());
        // What files say that they stand for. Each is read once.
        let said: RefCell<HashMap<Inner, Option<Named>>> = RefCell::default();
        let leads_to = |node: &Node| {
            let path = on_disk(&root, &node.path);
            let read = || {
                if node.seen.away {
                    let (id, revision) = files.stands()?.of(&path)?;
                    return Some((id, Some(revision)));
                }
                let mut bytes = vec![];
                let mut file = files.read(&path).ok()?;
                io::Read::read_to_end(&mut file, &mut bytes).ok()?;
                let link = DocumentLink::read(&bytes)?;
                (link.address == address).then_some((link.file, None))
            };
            let mut said = said.borrow_mut();
            said.entry(node.path.clone()).or_insert_with(read).clone()
        };
        let found = identify(self.known.entries(), &nodes, |node| {
            leads_to(node).map(|(id, _)| id)
        });
        self.hear_pins(&nodes, &found)?;
        self.empty(&nodes, &found)?;
        self.bin_there()?;
        let entries = self.known.entries();
        let is_named = |id: &Id| {
            let known = entries.get(id);
            known.is_some_and(|known| known.form == Form::Named)
        };
        let folders = found.node_of.iter();
        self.folders = folders
            .map(|(id, at)| (id.clone(), &nodes.all[*at]))
            .filter(|(id, node)| node.seen.kind == Kind::Folder || is_named(id))
            .map(|(id, node)| (id, node.path.clone()))
            .collect();
        self.tidy_later(&nodes, &found);
        self.tidy_going(&nodes, &found)?;
        let now = self.now();
        let plan = {
            let hash = |node: &Node| self.hashes.get(&hashed(&node.path, &node.seen)).cloned();
            let busy = |key: &str| {
                self.busy.contains_key(key)
                    || self.followed.contains(key)
                    || self.unmended.contains(key)
                    || self.later.get(key).is_some_and(|later| later.until > now)
            };
            // The key is where the file is by now, whatever it was called when it was sent.
            let becoming = self.going.iter().filter(|(_, going)| going.is_new());
            let becoming = becoming
                .map(|(path, going)| (going.sending.file.clone(), path.clone()))
                .collect();
            // Whoever empties a folder with a program does not think of the bin, and most never need this.
            let in_bin = OnceCell::new();
            let in_bin = |entry: &Agreed| {
                let all: &HashSet<_> = in_bin.get_or_init(|| {
                    let gone = self.known.entries().values().filter(|entry| {
                        entry.is_only_a_name() && !found.node_of.contains_key(&entry.id)
                    });
                    let gone: Vec<Seen> = gone.map(|entry| entry.seen).collect();
                    self.files.in_bin(&self.root, &gone)
                });
                entry.seen.identity.is_some_and(|one| all.contains(&one))
            };
            let system = self.files.system();
            let view = View::new(
                &self.all,
                &self.places,
                &self.without,
                &self.my_files,
                system,
            );
            let wishes = Wishes {
                all: &self.all,
                places: &self.places,
                choices: &self.choices,
                freeing: &self.freeing,
                opened: &self.opened,
                conflicts: &self.conflicts,
            };
            let facts = Facts {
                system,
                now,
                known: self.known.entries(),
                nodes: &nodes,
                found: &found,
                view: &view,
                rules: &self.rules,
                unread: self.tree.unread(),
                hash: &hash,
                leads_to: &leads_to,
                wants: &|id| wishes.want(id),
                in_place: self.files.stands().is_some(),
                becoming: &becoming,
                sent: &|id| self.going.contains_key(id),
                busy: &busy,
                waits: &|id| self.later.contains_key(id),
                agreed_to_go: &self.agreed_to_go,
                not_shifted: &self.not_shifted,
                in_bin: &in_bin,
            };
            plan(&facts, &mut self.patience)
        };
        let Plan {
            acts,
            mut troubles,
            question,
            asked,
            wake_ms,
            waiting,
            coming,
            held,
        } = plan;
        self.coming = coming;
        self.amounts = self.count_amounts();
        for path in self.tree.unread() {
            troubles.push(Trouble {
                path: path.clone(),
                id: None,
                here: None,
                why: Why::Denied,
            });
        }
        troubles.extend(self.tree.unnamed().map(|path| Trouble {
            path,
            id: None,
            here: None,
            why: Why::NoName,
        }));
        self.troubles = troubles;
        self.look_at_conflicts(&nodes, &found);
        self.waiting = waiting;
        self.question = question;
        self.asked = asked;
        if let Some(question) = &self.question {
            return Err(Stop::at(State::Asking(question.clone())));
        }

        self.queue.clear();
        let mut again = false;
        let mut acts = VecDeque::from(acts);
        while let Some(act) = acts.pop_front() {
            if self.carrier.halted.load(Ordering::Relaxed) {
                // The person paused or ended it, which is heard before the rest.
                again = true;
                break;
            }
            if matches!(act, Act::StandIn { .. }) {
                // Many of them are as much work for the disk as one.
                let mut some = vec![act];
                while some.len() < TOGETHER
                    && let Some(act) = acts.pop_front_if(|act| matches!(act, Act::StandIn { .. }))
                {
                    some.push(act);
                }
                again |= self.stand_in(some, &nodes, &found)? != Next::Waits;
                continue;
            }
            let next = self.act(act, &nodes, &found)?;
            again |= matches!(next, Next::Again | Next::Anew);
            if next == Next::Anew {
                break;
            }
        }
        let resting = wake_ms.is_some();
        again |= self.mark(&nodes, &found)?;
        self.tidy_wishes(&nodes, &found)?;
        // What somebody opened, and then small files: they are what people wait for.
        let opened = &self.opened;
        self.queue
            .make_contiguous()
            .sort_by_key(|job| (!opened.contains(job.key()), job.size()));
        self.agreed_to_go
            .retain(|id| self.known.entries().contains_key(id));
        let retry = self.later.values().map(|later| later.until);
        let unread = (!self.tree.unread().is_empty()).then(|| now + 30_000);
        let wake_ms = retry
            .chain(wake_ms)
            .chain(self.mend_at)
            .chain(unread)
            .filter(|at| *at > now)
            .min();
        let moving = !self.queue.is_empty() || !self.busy.is_empty();
        self.state = if again || moving || resting {
            State::Working
        } else {
            self.tidy_coming()?;
            self.settle_conflicts()?;
            self.look_through_old();
            self.tell_of(held);
            State::Even
        };
        Ok(Step { again, wake_ms })
    }

    /// Nothing moves any more, and these did not go. Where their folder is told of, that says it.
    fn tell_of(&mut self, held: Vec<Inner>) {
        for path in held {
            let is_told = |told: &Trouble| Path::new(&path).starts_with(&told.path);
            if !self.troubles.iter().any(is_told) {
                self.troubles.push(Trouble {
                    path,
                    id: None,
                    here: None,
                    why: Why::PlaceGone,
                });
            }
        }
    }

    /// Removes the beginnings of files that nobody waits for any more.
    fn tidy_coming(&mut self) -> Result<(), Stop> {
        for coming in self.known.comings()? {
            // What is to stand for a file is written in a moment, and nothing of it is worth keeping.
            let waits =
                self.later.contains_key(&coming.id) && coming.name != Self::written_as(&coming.id);
            if coming.placing.is_none() && !waits {
                let _ = self.files.remove(&self.carrier.hold(&coming.name));
                self.known.came(&coming.id)?;
            }
        }
        Ok(())
    }

    /// Forgets what did not go where something about it changed.
    fn tidy_later(&mut self, nodes: &Nodes, found: &Found) {
        let paths: HashMap<&str, &Seen> = nodes
            .all
            .iter()
            .map(|node| (node.path.as_str(), &node.seen))
            .collect();
        let (all, known) = (&self.all, self.known.entries());
        self.later.retain(|key, later| {
            if self.unmended.contains(key) {
                return true;
            }
            let here = match found.node_of.get(key) {
                Some(at) => Some(&nodes.all[*at].seen),
                None => paths.get(later.trouble.path.as_str()).copied(),
            };
            let still = here.is_some() || all.contains_key(key) || known.contains_key(key);
            still && here == later.here.as_ref() && all.get(key) == later.there.as_ref()
        });
    }

    /// An upload stays with its file when that gets another name: what of it arrived in Drive is this file, and no
    /// other. Without its file it is given up, and what did arrive comes here as any other file.
    fn tidy_going(&mut self, nodes: &Nodes, found: &Found) -> Result<(), Stop> {
        // From a folder that is not in Drive or takes nothing, a file may never set out. It would hold back for ever
        // what arrived of it.
        let sets_out = |node: &Node| {
            let takes = |id| id == MINE || self.all.get(id).is_some_and(|folder| folder.rights.add);
            !node.over && found.parent(node).is_some_and(takes)
        };
        let fresh: HashMap<&str, &Seen> = nodes
            .all
            .iter()
            .enumerate()
            .filter(|(at, node)| !found.id_of.contains_key(at) && sets_out(node))
            .map(|(_, node)| (node.path.as_str(), &node.seen))
            .collect();
        let entries = self.known.entries();
        let is_wanted = |key: &str, going: &Going| {
            if going.is_new() {
                fresh.contains_key(key)
            } else {
                entries.contains_key(key)
            }
        };
        let going = self.going.iter();
        let over = going.filter(|(key, going)| !is_wanted(key, going));
        let over: Vec<String> = over.map(|(key, _)| key.clone()).collect();
        self.followed.clear();
        for key in over {
            let going = self.going[&key].clone();
            let same = fresh.iter().filter(|(path, seen)| {
                going.is_new() && is_same(&going.seen, seen) && !self.going.contains_key(**path)
            });
            let path = same.map(|(path, _)| (*path).to_owned()).min();
            if self.busy.contains_key(&key) {
                self.followed.extend(path);
                continue;
            }
            if let Some(path) = path {
                self.known.goes(&path, &going)?;
                self.going.insert(path, going);
            }
            self.gone_with(&key)?;
        }
        Ok(())
    }

    pub fn status(&self) -> Status {
        let moving: Vec<Moving> = lock(&self.carrier.moving).values().cloned().collect();
        let mut left = Left::default();
        let lined_up = self.queue.iter().map(|job| (job.size(), job.way()));
        for (size, way) in lined_up.chain(self.busy.values().copied()) {
            match way {
                Some(true) => left.up += size,
                Some(false) => left.down += size,
                None => {}
            }
        }
        for one in &moving {
            let left = if one.up { &mut left.up } else { &mut left.down };
            *left = left.saturating_sub(one.done);
        }
        let mut troubles = self.troubles.clone();
        // What is on its way again is in no trouble now.
        let later = self
            .later
            .iter()
            .filter(|(key, _)| !self.busy.contains_key(*key));
        troubles.extend(later.map(|(_, later)| later.trouble.clone()));
        for trouble in &mut troubles {
            let is_here = |id: &Id| self.known.entries().contains_key(id);
            let path = trouble
                .id
                .as_ref()
                .is_none_or(is_here)
                .then_some(&trouble.path);
            trouble.here = path.cloned();
        }
        troubles.sort_by(|one, other| {
            (one.why.weight(), &one.path).cmp(&(other.why.weight(), &other.path))
        });
        troubles.dedup();
        let entries = self.known.entries().values();
        Status {
            state: self.state.clone(),
            moving,
            waiting: self.waiting,
            left,
            files: entries
                .filter(|entry| entry.sort != crate::known::Kind::Folder)
                .count(),
            troubles,
            conflicts: self.open_conflicts.clone(),
            taken_out: self.still_taken_out().cloned().collect(),
            paused_until: self.paused_until,
        }
    }

    /// Whether anything is on this computer alone.
    pub fn unsent(&self) -> usize {
        let troubles = self.status().troubles;
        let alone = troubles.iter();
        self.waiting
            + alone
                .filter(|trouble| trouble.id.is_none() && trouble.why.weight() == Weight::Attention)
                .count()
    }

    // Jobs.

    pub(crate) fn line_up(&mut self, job: Job) {
        self.queue.push_back(job);
    }
    /// The same job goes on before any other.
    pub(crate) fn go_on_with(&mut self, job: Job) {
        self.queue.push_front(job);
    }
    pub fn next_job(&mut self) -> Option<Job> {
        let sizes = self.queue.iter().map(Job::size);
        let large = self.busy.values().filter(|(size, _)| *size >= LARGE);
        let is_awaited = |job: &Job| self.opened.contains(job.key());
        let at = if self.queue.front().is_some_and(is_awaited) {
            0
        } else {
            next_of(sizes, large.count(), self.busy.len())?
        };
        let job = self.queue.remove(at)?;
        // Written before the first byte, so that whatever is in the folder for arriving files has a reason.
        if let Job::Take { entry, name, .. } = &job {
            let coming = crate::known::Coming {
                id: entry.id.clone(),
                revision: entry.revision,
                name: name.clone(),
                placing: None,
            };
            if let Err(fault) = self.known.comes(&coming) {
                self.state = State::Stuck(fault.to_string());
                return None;
            }
        }
        self.busy
            .insert(job.key().to_owned(), (job.size(), job.way()));
        Some(job)
    }
    pub fn queued(&self) -> bool {
        !self.queue.is_empty()
    }

    /// Takes over what came of a job.
    pub fn finish(&mut self, outcome: Outcome) {
        let job = match &outcome {
            Outcome::Examined { path, .. } => path.clone(),
            Outcome::Took { job, .. }
            | Outcome::Equal { job, .. }
            | Outcome::Gave { job, .. }
            | Outcome::Began { job, .. }
            | Outcome::Overtaken { job, .. }
            | Outcome::Failed { job, .. } => job.key().to_owned(),
        };
        self.busy.remove(&job);
        if let Err(stop) = self.settle(outcome) {
            self.queue.clear();
            self.state = stop.0;
        }
    }

    /// The bytes of a file came here, or are in Drive.
    pub(crate) fn passes(&mut self, path: &str, up: bool, size: u64) {
        self.carried += 1;
        self.passed.push_front(Passed {
            at_ms: self.now(),
            path: path.to_owned(),
            up,
            size,
        });
        self.passed.truncate(MOST_PASSED);
    }
    /// Keeps the blocks of a file that was read, until both sides agree on it.
    pub(crate) fn sums_up(&mut self, blocks: Option<Blocks>) {
        if let Some(blocks) = blocks {
            if self.sums.len() >= MOST_SUMS {
                self.sums.clear();
            }
            self.sums.insert(blocks.sha256.clone(), Arc::new(blocks));
        }
    }

    pub(crate) fn note(&mut self, what: What, name: &str) -> Result<(), Fault> {
        let at_ms = self.now();
        self.known.happened(&Happened {
            at_ms,
            what,
            name: name.to_owned(),
        })
    }
    pub(crate) fn agree(&mut self, entry: Agreed) -> Result<(), Stop> {
        Ok(self.known.agree(entry)?)
    }
}

/// Which job goes next: the first one, which is the smallest, but for large files when enough of them are on their way.
/// One large file always goes along with the small ones, which leave most of the network unused.
fn next_of(
    mut sizes: impl Iterator<Item = u64> + Clone,
    large: usize,
    busy: usize,
) -> Option<usize> {
    if large == 0
        && busy > 0
        && let Some(at) = sizes.clone().position(|size| size >= LARGE)
    {
        return Some(at);
    }
    sizes.position(|size| size < LARGE || large < LARGE_AT_ONCE)
}

/// Why nothing goes on, and when to look again.
pub(crate) struct Stop(pub State, pub Step);
impl Stop {
    pub(crate) fn at(state: State) -> Self {
        Self(state, Step::default())
    }
}
impl From<Fault> for Stop {
    fn from(fault: Fault) -> Self {
        // The store is what everything else rests on. The next step tries again.
        Self::at(State::Stuck(fault.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_files_do_not_wait_for_large_ones() {
        let next = |sizes: &[u64], large, busy| next_of(sizes.iter().copied(), large, busy);
        assert_eq!(next(&[], 0, 0), None);
        assert_eq!(next(&[1, 2, LARGE], 0, 0), Some(0));
        // One large file goes along with the small ones, and the rest of them after these.
        assert_eq!(next(&[1, 2, LARGE], 0, 1), Some(2));
        assert_eq!(next(&[1, 2, LARGE], 1, 2), Some(0));
        assert_eq!(next(&[1, 2], 0, 1), Some(0));
        assert_eq!(next(&[LARGE, LARGE], 2, 2), Some(0));
        assert_eq!(next(&[LARGE, LARGE], LARGE_AT_ONCE, 3), None);
        // One that has just begun stands before the others.
        assert_eq!(next(&[LARGE, 1, LARGE], LARGE_AT_ONCE, 5), Some(1));
    }
}
