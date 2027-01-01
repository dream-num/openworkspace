//! Does the turns that wait for this computer. Each program that the person connected is a line of its own: it does one
//! turn at a time, and the others wait. For as long as the runner is there it says that the computer is there, and why
//! a program cannot answer now.
//!
//! It knows neither the network nor a window: the workspace is a [`Desk`], and what the client has to keep or show
//! comes out as [`News`].

mod turn;

use crate::{
    Can, End, Event, Kind, Limits, Problem, Program, Reason, Task,
    find::folder_fits,
    probe, start,
    work::{Desk, Key, LOST, Ruling, SEEN, Seen, Trouble, Unheard, cut, told},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Conversations of one program whose threads are remembered.
const THREADS: usize = 200;

/// What this computer remembers of a connection. The folder's path is nowhere else, and the key is not here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The connection's id at the workspace.
    pub id: String,
    pub agent: String,
    pub folder: Option<PathBuf>,
    pub checked: Option<Checked>,
    pub threads: Vec<Thread>,
}

/// How the program was found the last time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Checked {
    pub version: String,
    pub change: bool,
    pub command: bool,
    pub outside: bool,
    /// It was looked at as it runs in the person's own terminal, where nothing of the three above was tried.
    pub terminal: bool,
    pub trouble: Option<Trouble>,
    /// In seconds since 1970.
    pub at: u64,
}

/// The program's own thread of a conversation, and the run that it knows last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thread {
    pub session: String,
    pub run: String,
    pub thread: String,
    /// A cache hint for the last successful turn. No image content is persisted here.
    pub images: Option<u64>,
    pub surroundings: Option<u64>,
    /// Whether it began as one that may change files, and as one that may ask for a command outside of the sandbox:
    /// what a thread has at hand is settled at its beginning.
    pub changes: bool,
    pub outside: bool,
    /// Or as in the person's own terminal, whose threads know other settings.
    pub terminal: bool,
}

#[derive(Clone, Debug)]
pub struct Bound {
    pub kept: Kept,
    pub key: Key,
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// What is to be remembered from now on.
    Kept(Kept),
    /// The workspace does not know the connection any more.
    Gone(String),
}

/// What the person reads in their own words: why a turn came to nothing, or what a question lacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    Problem(Problem),
    Reason(Reason),
    /// The client closed in the middle of it.
    Leaves,
    /// The workspace does not take all of what a program asks for. So many letters of it are missing.
    Cut(usize),
}

type Look = dyn Fn(&[Kind]) -> Vec<Program> + Send + Sync;
type Words = dyn Fn(Kind, &Why) -> String + Send + Sync;

pub struct Around {
    pub desk: Box<dyn Desk>,
    /// The client's own folder for these programs.
    pub place: PathBuf,
    pub look: Box<Look>,
    pub words: Box<Words>,
    pub tell: Box<dyn Fn(News) + Send + Sync>,
    pub limits: Limits,
    pub pace: Pace,
}

/// The times it goes by, which a test makes shorter.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    /// Between two words that the computer is there, and after one that did not arrive.
    pub seen: Duration,
    pub again: Duration,
    /// How long the pieces of an answer are gathered.
    pub gather: Duration,
    /// Without an answer of the workspace, until a turn is given up. The workspace has done so by then.
    pub lost: Duration,
    /// Until a program that could not answer is looked at again, and one that could.
    pub ill: Duration,
    pub well: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            seen: SEEN,
            again: Duration::from_secs(15),
            gather: Duration::from_millis(120),
            lost: LOST,
            ill: Duration::from_secs(5 * 60),
            well: Duration::from_secs(24 * 60 * 60),
        }
    }
}

pub struct Runner(Arc<Shared>);

struct Shared {
    around: Around,
    lines: Mutex<Vec<Arc<Line>>>,
    /// What an administrator says of versions, once it was heard. It holds for every program of this computer.
    rulings: Mutex<Option<Vec<Ruling>>>,
    leaves: AtomicBool,
    /// Wakes who says that the computer is there, and who looks at the programs.
    beat: Bell,
    watch: Bell,
}

/// One connection.
struct Line {
    id: String,
    kind: Kind,
    key: Mutex<Key>,
    kept: Mutex<Kept>,
    /// The program, once it was looked for.
    program: Mutex<Option<Program>>,
    looked: Bell,
    queue: Mutex<Queue>,
    said: Mutex<Reported>,
    /// It is to be looked at now, whatever was found before.
    anew: AtomicBool,
    /// Whether the workspace has it run as in the person's own terminal, once it said so.
    terminal: Mutex<Option<bool>>,
    over: AtomicBool,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<String>,
    /// The turn that is done now, and whether somebody does the queue at all.
    now: Option<String>,
    works: bool,
}

/// What the workspace was told of a program, and what it is to be told.
#[derive(Default)]
struct Reported {
    now: Told,
    /// Whether anything was told since this client began: what it told before it closed may be old.
    told: Option<Told>,
}
#[derive(Clone, Default)]
struct Told {
    version: Option<String>,
    untested: bool,
    models: Option<Value>,
    trouble: Option<Trouble>,
}

#[derive(Default)]
struct Bell(Mutex<u64>, Condvar);
impl Bell {
    fn ring(&self) {
        *self.0.lock().unwrap() += 1;
        self.1.notify_all();
    }
    fn count(&self) -> u64 {
        *self.0.lock().unwrap()
    }
    /// Until it rings after `heard`, or for that long. Answers how often it rang.
    fn wait(&self, heard: u64, most: Duration) -> u64 {
        let count = self.0.lock().unwrap();
        let waited = self
            .1
            .wait_timeout_while(count, most, |count| *count == heard);
        *waited.unwrap().0
    }
}

/// Where a connection's program keeps what is its own. The id is the workspace's word, and names one folder and no way
/// out of it.
pub fn own(place: &Path, connection: &str) -> PathBuf {
    let mut name = String::from("c-");
    for byte in connection.bytes().take(100) {
        match byte {
            b'a'..=b'z' | b'0'..=b'9' | b'-' => name.push(byte.into()),
            other => name.push_str(&format!("_{other:02x}")),
        }
    }
    place.join(name)
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap_or_default().as_secs()
}

impl Runner {
    pub fn new(around: Around) -> Self {
        let shared = Arc::new(Shared {
            around,
            lines: Mutex::default(),
            rulings: Mutex::default(),
            leaves: AtomicBool::new(false),
            beat: Bell::default(),
            watch: Bell::default(),
        });
        let (beats, watches) = (shared.clone(), shared.clone());
        std::thread::spawn(move || beats.beats());
        std::thread::spawn(move || watches.watches());
        Self(shared)
    }

    /// The connections of this computer. One that is no longer among them ends what it does.
    pub fn set(&self, bound: Vec<Bound>) {
        let mut lines = self.0.lines.lock().unwrap();
        let before = std::mem::take(&mut *lines);
        for Bound { kept, key } in bound {
            let Some(kind) = Kind::of(&kept.agent) else {
                continue;
            };
            let known = before.iter().find(|line| line.id == kept.id);
            let line = known.filter(|line| line.kind == kind).cloned();
            lines.push(match line {
                Some(line) => {
                    let mut now = line.kept.lock().unwrap();
                    if now.folder != kept.folder {
                        // Another folder is another project, and a thread belongs to one.
                        now.threads.clear();
                        now.folder = kept.folder;
                        line.anew.store(true, Ordering::Release);
                    }
                    drop(now);
                    *line.key.lock().unwrap() = key;
                    line
                }
                None => Arc::new(Line {
                    id: kept.id.clone(),
                    kind,
                    key: Mutex::new(key),
                    kept: Mutex::new(kept),
                    program: Mutex::default(),
                    looked: Bell::default(),
                    queue: Mutex::default(),
                    said: Mutex::default(),
                    anew: AtomicBool::new(false),
                    terminal: Mutex::default(),
                    over: AtomicBool::new(false),
                }),
            });
        }
        for line in before {
            if !lines.iter().any(|kept| Arc::ptr_eq(kept, &line)) {
                line.over.store(true, Ordering::Release);
            }
        }
        drop(lines);
        self.0.watch.ring();
        self.0.beat.ring();
    }

    /// Asks the workspace what waits, as after the network came back.
    pub fn ask(&self) {
        self.0.beat.ring();
    }

    /// A turn waits for a connection. One of another computer is not this runner's.
    pub fn asked(&self, connection: &str, task: &str) {
        let line = self.0.line(connection);
        if let Some(line) = line {
            self.0.queue(&line, task);
        }
    }

    /// Looks at a program again, as after the person signed in.
    pub fn check(&self, connection: &str) {
        if let Some(line) = self.0.line(connection) {
            line.anew.store(true, Ordering::Release);
            self.0.watch.ring();
        }
    }

    /// Ends everything and says that the computer is gone, within that time.
    pub fn leave(&self, most: Duration) {
        let until = Instant::now() + most;
        self.0.leaves.store(true, Ordering::Release);
        self.0.beat.ring();
        self.0.watch.ring();
        let lines = std::mem::take(&mut *self.0.lines.lock().unwrap());
        let (tell, told) = mpsc::channel();
        let count = lines.len();
        for line in lines {
            let (shared, tell) = (self.0.clone(), tell.clone());
            std::thread::spawn(move || {
                // The turn it does says its last word first.
                while line.queue.lock().unwrap().works && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(10));
                }
                let seen = Seen {
                    id: line.id.clone(),
                    key: line.key(),
                    leaving: true,
                    ..Seen::default()
                };
                let _ = shared.around.desk.seen(&seen);
                let _ = tell.send(());
            });
        }
        for _ in 0..count {
            let left = until.saturating_duration_since(Instant::now());
            if told.recv_timeout(left).is_err() {
                break;
            }
        }
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.0.leaves.store(true, Ordering::Release);
        self.0.beat.ring();
        self.0.watch.ring();
    }
}

impl Line {
    fn key(&self) -> Key {
        self.key.lock().unwrap().clone()
    }
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap()
    }
    fn trouble(&self) -> Option<Trouble> {
        self.kept().checked.as_ref()?.trouble
    }
}

impl Shared {
    fn leaves(&self) -> bool {
        self.leaves.load(Ordering::Acquire)
    }
    fn lines(&self) -> Vec<Arc<Line>> {
        self.lines.lock().unwrap().clone()
    }
    fn line(&self, id: &str) -> Option<Arc<Line>> {
        self.lines().into_iter().find(|line| line.id == id)
    }
    fn tell(&self, news: News) {
        (self.around.tell)(news);
    }

    /// Says that the computer is there, again and again.
    fn beats(self: &Arc<Self>) {
        while !self.leaves() {
            let heard = self.beat.count();
            let mut reached = true;
            for line in self.lines() {
                reached &= self.seen(&line);
            }
            let pace = &self.around.pace;
            self.beat
                .wait(heard, if reached { pace.seen } else { pace.again });
        }
    }

    /// Says it for one connection, with what changed about its program. Answers whether the workspace was reached.
    fn seen(self: &Arc<Self>, line: &Arc<Line>) -> bool {
        let mut seen = Seen {
            id: line.id.clone(),
            key: line.key(),
            ..Seen::default()
        };
        let now = {
            let said = line.said.lock().unwrap();
            let now = said.now.clone();
            // Nothing is said of a program before it was looked at.
            let known = now.version.is_some() || now.trouble.is_some();
            if known {
                let before = said.told.clone().unwrap_or_default();
                seen.version = now
                    .version
                    .clone()
                    .filter(|_| now.version != before.version);
                seen.untested = seen.version.is_some().then_some(now.untested);
                seen.models = now.models.clone().filter(|_| now.models != before.models);
                let changed = said.told.is_none() || now.trouble != before.trouble;
                seen.problem = changed.then_some(now.trouble);
            }
            known.then_some(now)
        };
        match self.around.desk.seen(&seen) {
            Ok(answer) => {
                if let Some(now) = now {
                    line.said.lock().unwrap().told = Some(now);
                }
                if !answer.refused {
                    self.rule(answer.versions);
                    self.runs_as(line, answer.terminal);
                }
                for task in answer.tasks {
                    self.queue(line, &task);
                }
                true
            }
            Err(Unheard::Refused | Unheard::Gone) => {
                self.forget(line);
                true
            }
            Err(Unheard::Wrong) => {
                // It is not told the same again, and still hears that the computer is there.
                line.said.lock().unwrap().told = now;
                true
            }
            Err(Unheard::Offline | Unheard::SignedOut) => false,
        }
    }

    /// Takes how the program is to run now. What was found of the other way says nothing of this one.
    fn runs_as(&self, line: &Line, terminal: bool) {
        let before = line.terminal.lock().unwrap().replace(terminal);
        let found = line.kept().checked.as_ref().map(|checked| checked.terminal);
        if before.or(found).is_some_and(|before| before != terminal) {
            line.anew.store(true, Ordering::Release);
            self.watch.ring();
        }
    }

    /// Takes what an administrator says of versions now. A program of whom something else is said is looked at again.
    fn rule(&self, next: Vec<Ruling>) {
        let mut rulings = self.rulings.lock().unwrap();
        if rulings.as_ref() == Some(&next) {
            return;
        }
        *rulings = Some(next);
        let rulings = rulings.clone().unwrap_or_default();
        let mut changed = false;
        for line in self.lines() {
            let program = line.program.lock().unwrap();
            let Some(program) = program.as_ref() else {
                continue;
            };
            if program.ruled != Ruling::on(&rulings, line.kind, &program.version) {
                line.anew.store(true, Ordering::Release);
                changed = true;
            }
        }
        if changed {
            self.watch.ring();
        }
    }

    /// The connection is gone, and what it does is over.
    fn forget(&self, line: &Arc<Line>) {
        let mut lines = self.lines.lock().unwrap();
        let before = lines.len();
        lines.retain(|known| !Arc::ptr_eq(known, line));
        let known = lines.len() < before;
        drop(lines);
        line.over.store(true, Ordering::Release);
        if known {
            self.tell(News::Gone(line.id.clone()));
        }
    }

    /// Looks at the programs: at the beginning, when somebody asks, and from time to time.
    fn watches(self: &Arc<Self>) {
        while !self.leaves() {
            let heard = self.watch.count();
            let wanted: Vec<_> = self
                .lines()
                .into_iter()
                .filter(|line| self.wants_a_look(line))
                .collect();
            if !wanted.is_empty() {
                self.look(&wanted);
            }
            let pace = &self.around.pace;
            let ill = self.lines().iter().any(|line| line.trouble().is_some());
            self.watch
                .wait(heard, if ill { pace.ill } else { pace.well });
        }
    }

    fn wants_a_look(&self, line: &Line) -> bool {
        if line.anew.load(Ordering::Acquire) || line.program.lock().unwrap().is_none() {
            return true;
        }
        let kept = line.kept();
        let Some(checked) = &kept.checked else {
            return true;
        };
        let age = Duration::from_secs(now().saturating_sub(checked.at));
        let pace = &self.around.pace;
        checked.trouble.is_some() && age >= pace.ill || age >= pace.well
    }

    /// Finds the programs of these connections, and asks each what it offers. No model is asked.
    fn look(self: &Arc<Self>, lines: &[Arc<Line>]) {
        // What a version may do is heard first, or a program would be shown as held to reading for a moment.
        // The same goes for how it runs. Without the network it is looked at as it ran before.
        for line in lines {
            let unheard = line.terminal.lock().unwrap().is_none();
            if unheard || self.rulings.lock().unwrap().is_none() {
                self.seen(line);
            }
        }
        let rulings = self.rulings.lock().unwrap().clone().unwrap_or_default();
        let mut kinds: Vec<Kind> = lines.iter().map(|line| line.kind).collect();
        kinds.sort_by_key(|kind| kind.id());
        kinds.dedup();
        let found = (self.around.look)(&kinds).into_iter();
        let found: Vec<_> = found.map(|program| program.under(&rulings)).collect();
        let mut asked: HashMap<(Kind, bool), Result<crate::Probe, Problem>> = HashMap::new();
        for line in lines {
            line.anew.store(false, Ordering::Release);
            if self.leaves() {
                return;
            }
            let program = found.iter().find(|program| program.kind == line.kind);
            let ran = |checked: &Checked| checked.terminal;
            let terminal = *line.terminal.lock().unwrap();
            let terminal = terminal.unwrap_or_else(|| line.kept().checked.as_ref().is_none_or(ran));
            let probed = match program {
                None => Err(Problem::Missing),
                Some(program) => asked
                    .entry((line.kind, terminal))
                    .or_insert_with(|| {
                        let own = self.around.place.join("probe").join(line.kind.id());
                        probe(program, &own, terminal)
                    })
                    .clone(),
            };
            self.found(line, program, terminal, &probed);
        }
    }

    fn found(
        &self,
        line: &Line,
        program: Option<&Program>,
        terminal: bool,
        probed: &Result<crate::Probe, Problem>,
    ) {
        let Can {
            read,
            change,
            command,
            outside,
        } = probed.as_ref().map(|probe| probe.can).unwrap_or_default();
        let mut kept = line.kept();
        let folder = kept
            .folder
            .as_ref()
            .is_none_or(|folder| folder_fits(folder));
        let trouble = match probed {
            Err(Problem::Missing) => Some(Trouble::Missing),
            Err(_) => Some(Trouble::Failed),
            Ok(probe) if !probe.signed_in => Some(Trouble::SignedOut),
            Ok(_) if !(read || terminal) || !folder => Some(Trouble::Failed),
            Ok(_) => None,
        };
        kept.checked = Some(Checked {
            version: program
                .map(|program| program.version.clone())
                .unwrap_or_default(),
            change,
            command,
            outside,
            terminal,
            trouble,
            at: now(),
        });
        let news = kept.clone();
        drop(kept);
        *line.program.lock().unwrap() = program.cloned();
        {
            let mut said = line.said.lock().unwrap();
            said.now.trouble = trouble;
            if let Some(program) = program {
                said.now.version = Some(cut(&program.version, 40));
                said.now.untested = !program.tried();
            }
            // Which models there are is known to a person who is signed in.
            if let Ok(probe) = probed
                && probe.signed_in
                && !probe.models.is_empty()
            {
                said.now.models = Some(told(&probe.models));
            }
        }
        line.looked.ring();
        self.tell(News::Kept(news));
        self.beat.ring();
    }

    /// What a turn showed about the program.
    fn turned(&self, line: &Line, trouble: Option<Trouble>) {
        let mut kept = line.kept();
        let Some(checked) = &mut kept.checked else {
            return;
        };
        if checked.trouble == trouble {
            return;
        }
        checked.trouble = trouble;
        checked.at = now();
        let news = kept.clone();
        drop(kept);
        line.said.lock().unwrap().now.trouble = trouble;
        self.tell(News::Kept(news));
        self.beat.ring();
        self.watch.ring();
    }

    /// Puts a turn behind those that wait, and begins with the first.
    fn queue(self: &Arc<Self>, line: &Arc<Line>, task: &str) {
        let mut queue = line.queue.lock().unwrap();
        let known = queue.now.as_deref() == Some(task) || queue.waiting.iter().any(|id| id == task);
        if known || line.over.load(Ordering::Acquire) || self.leaves() {
            return;
        }
        queue.waiting.push_back(task.to_owned());
        if std::mem::replace(&mut queue.works, true) {
            return;
        }
        drop(queue);
        let (shared, line) = (self.clone(), line.clone());
        std::thread::spawn(move || {
            loop {
                let task = {
                    let mut queue = line.queue.lock().unwrap();
                    let ends = shared.leaves() || line.over.load(Ordering::Acquire);
                    queue.now = queue.waiting.pop_front().filter(|_| !ends);
                    let Some(task) = queue.now.clone() else {
                        queue.works = false;
                        break;
                    };
                    task
                };
                shared.turn(&line, &task);
            }
        });
    }
}

/// A question without the workspace, to see whether a program answers at all, as it will run: as in the `terminal`, or
/// held to reading. It gets a no to whatever it asks, and keeps nothing of it. Once `stop` says so the program is ended, and nobody waits for what it says.
pub fn try_out(
    program: &Program,
    place: &Path,
    folder: Option<&Path>,
    terminal: bool,
    prompt: &str,
    stop: &AtomicBool,
) -> Result<String, Why> {
    let task = Task {
        own: place.join("probe").join(program.kind.id()),
        folder: folder.map(Path::to_owned),
        prompt: prompt.to_owned(),
        terminal,
        ..Task::default()
    };
    let limits = Limits {
        whole: Duration::from_secs(120),
        ..Limits::default()
    };
    let run = start(program, task, limits).map_err(Why::Problem)?;
    let mut asked = HashSet::new();
    loop {
        if stop.load(Ordering::Acquire) {
            return Err(Why::Leaves);
        }
        match run.next(Duration::from_millis(200)) {
            Some(Event::Done(End::Done(answer))) => return Ok(answer),
            Some(Event::Done(End::Failed(reason))) => return Err(Why::Reason(reason)),
            Some(Event::Done(End::Cancelled)) => return Err(Why::Leaves),
            Some(Event::Ask { id, .. }) if asked.insert(id.clone()) => run.answer(&id, false),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_has_one_folder_whatever_it_is_called() {
        let place = Path::new("place");
        assert_eq!(own(place, "d-1f"), place.join("c-d-1f"));
        assert_eq!(
            own(place, "../../Notes"),
            place.join("c-_2e_2e_2f_2e_2e_2f_4eotes")
        );
        assert_ne!(own(place, "A"), own(place, "a"));
        assert_eq!(own(place, "").parent(), Some(place));
    }
}
