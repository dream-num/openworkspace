//! The engine at work: one thread that decides and is the only one to change anything, and a few that carry bytes.
//! It sleeps until the system, Drive or the person says something, or until the time the engine named.

use crate::{
    carry::{Carrier, Gate, Job, Outcome},
    disk::Disk,
    drive::Drive,
    engine::{Engine, Options, Words},
    files::{Files, Opened, Service, Sign, Signs},
    first::{self, First},
    folder::Unfit,
    known::{Choice, Fault, Happened, Known},
    nearby::{self, Given, Nearby, Wish},
    pace::{Limits, Pace},
    remote::{Id, Remote},
    report::{Answer, Keep, Passed, Question, State, Status, Trouble, Weight, Why},
    stand::{Amount, Inside},
    tree::{Inner, on_disk},
    watch::{Watch, watch},
};
use ows_client::{Api, api, live::Event};
use std::{
    any::Any,
    fs,
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// How many files are on their way at once. The engine keeps some of them for small ones.
const AT_ONCE: usize = 6;
/// Everything is looked at once in this time, whatever was heard.
const EVERYTHING: Duration = Duration::from_secs(60 * 60);
/// The same where the system does not say what changes.
const UNWATCHED: Duration = Duration::from_secs(60);
/// What happens together is looked at together.
const TOGETHER: Duration = Duration::from_millis(300);
/// How often progress is shown.
const PROGRESS: Duration = Duration::from_millis(500);
/// How long those who carry bytes are waited for when their work ends.
const LEAVING: Duration = Duration::from_secs(2);
/// How many things that happened are kept at hand.
const LATELY: usize = 50;
/// So many things that wait for the person get a sign in the system's own windows.
const MOST_SIGNS: usize = 200;
/// What the signs are written down as.
const SIGNS: &str = "signs";
/// While files are on their way, what is new is planned this long after the last time, and never for more than a tenth
/// of the time: a folder with a hundred thousand files takes a while to look through.
const BETWEEN: Duration = Duration::from_secs(1);
const SHARE: u32 = 10;
/// So long somebody nearby waits for a file to be found. While the engine is at something else, Drive gives it.
const FIND: Duration = Duration::from_millis(700);
/// A computer that sleeps does not wake up for a time that was named. It is looked at the clock this often.
const LOOK: Duration = Duration::from_secs(30);

enum Order {
    Here(Option<Vec<PathBuf>>),
    There(Option<Id>),
    /// What came of a job, and the number of the crew that did it.
    Done(usize, Box<Outcome>),
    Keep(Id),
    Leave(Id),
    LeaveOut(Id),
    TakeIn(Id),
    Choose(Id, Choice),
    FreeUp(Id),
    /// A file whose bytes are only in Drive is to come.
    Fetch(Id, Sender<Fetched>),
    /// The system fetched one by itself, or could not.
    Opened(Opened),
    Inside(Id, Sender<Vec<Inside>>),
    About(Vec<Id>, Sender<Vec<Inside>>),
    WhereIs(Id, Sender<PathBuf>),
    Ignore(Vec<String>),
    Limit(Limits),
    Pause(bool, Option<i64>),
    Nearby(bool),
    /// Somebody nearby wants the file of this entry and may have it.
    Give(Id, Sender<Option<Given>>),
    /// Something else is to be shown of it.
    Gave,
    Answer(Answer),
    Resolve(String, Keep, Sender<Option<Why>>),
    TakenOut(bool),
    TryAgain,
    MovedTo(PathBuf, Sender<bool>),
    Stop(Sender<Vec<Trouble>>),
    End,
    /// A thread that carries bytes met a fault of the program.
    Broken(usize, Box<dyn Any + Send>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub id: Id,
    pub name: String,
    /// A file may have a choice of its own too.
    pub is_folder: bool,
    /// Where it is in the synced folder, or would be: "My files/Team/Film.mov".
    pub path: Inner,
    /// Whether all bytes in it are here, or come when a file is opened. It is the chosen one of the two in the menu of
    /// its row, and its line says it where it is `Fetched`.
    pub choice: Choice,
    /// How much of it is here, only in Drive, and still to come. "Free up space" stands in its menu while `amount.here`
    /// has bytes. For what is in `without` it is nothing.
    pub amount: Amount,
}

/// What came of asking for a file whose bytes are only in Drive (`Sync::fetch`). It is asked when the person opened the
/// small file that stands for it, "Report.pdf.indrive", or chose to open it from here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetched {
    /// It is here now. Its own program opens it, and nothing is said.
    Here(PathBuf),
    /// It cannot come, for this reason, which is said as for a trouble. The file's page in the client opens instead.
    Not(Why),
    /// Nothing comes while the folder stands so: paused, offline, signed out, asking, stuck or broken. That is said, and
    /// for a pause that it can be ended. The file comes later without being asked for again, once that is over.
    While(State),
    /// It is in no folder that is kept here. The file's page in the client opens.
    Unknown,
}

/// What the interface shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub folder: PathBuf,
    /// The folders of Drive that are kept here.
    pub places: Vec<Place>,
    /// Those in them that are only in Drive.
    pub without: Vec<Place>,
    /// The files and folders in them that the person chose something else for than what is around them. To be listed
    /// under their folder, or behind it as "3 with a choice of their own", so that nobody has to look for them.
    pub chosen: Vec<Place>,
    /// Names that are kept out on both sides.
    pub ignored: Vec<String>,
    pub limits: Limits,
    pub status: Status,
    /// Bytes in a second, and how many seconds what is lined up takes at this pace.
    pub speed: u64,
    pub seconds_left: Option<u64>,
    /// How many files are on this computer alone.
    pub unsent: usize,
    /// The newest first.
    pub happened: Vec<Happened>,
    /// The files that came and went since the start, the newest first.
    pub passed: Vec<Passed>,
    /// Whether files come from computers nearby too, and go there. The switch is shown unless `nearby.state` is
    /// `NotAllowed`, which is known soon after the start, and it is on where `nearby.wanted` is.
    pub nearby: nearby::Shown,
}

/// The synced folder of one person. Ends when it is dropped, and waits until what it was at is written, but not for the
/// network: a file that was on its way goes on where it stood at the next start.
pub struct Sync {
    tell: Sender<Order>,
    halted: Arc<AtomicBool>,
    shown: Arc<Mutex<Shown>>,
    thread: Option<JoinHandle<()>>,
}

/// What a synced folder works with.
#[derive(Clone)]
pub struct Setting {
    pub files: Arc<dyn Files>,
    pub remote: Arc<dyn Remote>,
    /// The application's own folder for this account.
    pub data: PathBuf,
    pub words: Words,
}

/// The time as the engine counts it, in milliseconds since 1970.
pub fn clock() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as i64)
}
fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Setting {
    /// The computer's disk and the workspace `api` is connected to.
    pub fn new(api: Api, data: PathBuf, words: Words) -> Self {
        Self {
            files: Arc::new(Disk::default()),
            remote: Arc::new(Drive::new(api)),
            data,
            words,
        }
    }
    fn options(self) -> Result<Options, Unfit> {
        fs::create_dir_all(&self.data).map_err(Unfit::Here)?;
        Ok(Options {
            files: self.files,
            remote: self.remote,
            known: Known::open(&self.data.join("sync.sqlite")).map_err(Unfit::Store)?,
            words: self.words,
            clock: Arc::new(clock),
        })
    }
    /// What is chosen beforehand when a first sync asks whether so many bytes are to come at once or when they are
    /// opened. `bytes` is what would come: `First::down`, or the size of all that was picked for an empty folder.
    pub fn proposal(&self, folder: &Path, bytes: u64) -> Choice {
        first::proposal(self.files.as_ref(), folder, bytes)
    }
    /// What `begin` would do with a folder that has files in it already.
    pub fn first(&self, folder: &Path, places: &[Id], without: &[Id]) -> api::Answer<First> {
        let (files, remote) = (self.files.as_ref(), self.remote.as_ref());
        let my_files = &self.words.my_files;
        first::first(files, remote, folder, my_files, places, without)
    }
    /// Goes on with the folder that was synced before. None where there is none.
    pub fn open(self, changed: impl Fn() + Send + 'static) -> Result<Option<Sync>, Unfit> {
        if !self.data.join("sync.sqlite").exists() {
            return Ok(None);
        }
        let engine = Engine::open(self.options()?).map_err(Unfit::Store)?;
        Ok(engine.map(|engine| Sync::start(engine, changed)))
    }
    /// Begins to sync a folder, with these folders of Drive in it and those in them left out that are named too. `merge`
    /// takes a folder that has files in it already. What is in that is here already and stays.
    pub fn begin(
        self,
        folder: &Path,
        places: &[Id],
        without: &[Id],
        choice: Choice,
        merge: bool,
        changed: impl Fn() + Send + 'static,
    ) -> Result<Sync, Unfit> {
        let mut engine = Engine::found(self.options()?, folder, merge)?;
        for place in places {
            engine.keep(place).map_err(Unfit::Store)?;
            engine.choose(place, choice).map_err(Unfit::Store)?;
        }
        for folder in without {
            engine.leave_out(folder).map_err(Unfit::Store)?;
        }
        Ok(Sync::start(engine, changed))
    }
}

impl Sync {
    /// `changed` is called whenever something else is to be shown, on the engine's thread.
    pub fn start(engine: Engine, changed: impl Fn() + Send + 'static) -> Self {
        let (tell, orders) = mpsc::channel();
        let shown = Arc::new(Mutex::new(Shown::default()));
        let halted = engine.carrier().halted;
        let run = Run {
            engine,
            orders,
            tell: tell.clone(),
            shown: shown.clone(),
            changed: Box::new(changed),
            watch: None,
            running: 0,
            crews: 0,
            first: 0,
            pace: Pace::default(),
            asked: vec![],
            served: None,
            signs: Signs::new(),
        };
        let thread = thread::Builder::new().name("sync".into());
        let thread = thread.spawn(move || run.live()).ok();
        Self {
            tell,
            halted,
            shown,
            thread,
        }
    }

    pub fn shown(&self) -> Shown {
        lock(&self.shown).clone()
    }
    /// Something happened in the workspace, as the live channel tells it.
    pub fn hear(&self, event: &Event) {
        let one = match event.kind.as_str() {
            "files.file.deleted" => None,
            kind if kind.starts_with("files.file.") || kind.starts_with("drive.file.") => {
                event.subject.as_deref()
            }
            "authorization.access.changed" | "authorization.protection.changed" => {
                event.data["resource"].as_str()
            }
            kind if kind.starts_with("drive.drive.") => None,
            _ => return,
        };
        self.changed_there(one);
    }
    /// An entry changed in Drive. None where something may have been missed.
    pub fn changed_there(&self, id: Option<&str>) {
        self.order(Order::There(id.map(Into::into)));
    }
    pub fn keep(&self, id: &str) {
        self.order(Order::Keep(id.into()));
    }
    pub fn leave(&self, id: &str) {
        self.order(Order::Leave(id.into()));
    }
    /// Leaves a folder in one of the kept ones out of it.
    pub fn leave_out(&self, id: &str) {
        self.order(Order::LeaveOut(id.into()));
    }
    pub fn take_in(&self, id: &str) {
        self.order(Order::TakeIn(id.into()));
    }
    /// The bytes of a file, or of everything in a folder, are always here, or come when a file is opened. `id` is a
    /// folder that is kept, or anything in one. A choice for something in it goes with it.
    pub fn choose(&self, id: &str, choice: Choice) {
        self.order(Order::Choose(id.into(), choice));
    }
    /// The space a file or a folder takes here is free once Drive has all of it. From then on its files come when they
    /// are opened, so its choice is `Fetched` afterwards. Offered while something of it is here. It needs no question
    /// before: nothing is lost by it. A file that a program has open is a trouble with `InUse` until it is closed.
    pub fn free_up(&self, id: &str) {
        self.order(Order::FreeUp(id.into()));
    }
    /// Gets a file whose bytes are only in Drive, before everything else that is on its way. The answer comes when it is
    /// there, which takes as long as its bytes do: `Status::moving` shows it meanwhile. For a file that is here the
    /// answer comes at once.
    pub fn fetch(&self, id: &str) -> Receiver<Fetched> {
        let (tell, answer) = mpsc::channel();
        self.order(Order::Fetch(id.into(), tell));
        answer
    }
    /// What is in a folder that is kept, however deep that one is, and what the person chose about it: folders first, by
    /// name. Asked when the person looks into a folder, and again after a choice. For the folders that are kept
    /// themselves there is `Shown::places`.
    pub fn inside(&self, folder: &str) -> Receiver<Vec<Inside>> {
        let (tell, answer) = mpsc::channel();
        self.order(Order::Inside(folder.into(), tell));
        answer
    }
    /// How it stands with each of these, wherever it is: for a list of files that is no folder, as of a search. What is
    /// not in the folder is not in the answer.
    pub fn about(&self, ids: Vec<Id>) -> Receiver<Vec<Inside>> {
        let (tell, answer) = mpsc::channel();
        self.order(Order::About(ids, tell));
        answer
    }
    /// Where an entry of the folder is on the computer, or will be once it came.
    pub fn where_is(&self, id: &str) -> Receiver<PathBuf> {
        let (tell, answer) = mpsc::channel();
        self.order(Order::WhereIs(id.into(), tell));
        answer
    }
    /// Keeps out what has one of these names, as `ignore.rs` reads them.
    pub fn ignore(&self, rules: Vec<String>) {
        self.order(Order::Ignore(rules));
    }
    pub fn limit(&self, limits: Limits) {
        self.order(Order::Limit(limits));
    }
    /// Whether files may come from the person's and colleagues' computers in the same network, and go to them. Off until
    /// somebody says so, and it stays as it was said. macOS asks the person about the local network when it first
    /// connects, so this is only to be called with their yes.
    pub fn nearby(&self, on: bool) {
        self.order(Order::Nearby(on));
    }
    pub fn pause(&self, paused: bool) {
        self.pause_until(paused, None);
    }
    /// Pauses until this time, as `clock` counts it.
    pub fn pause_until(&self, paused: bool, until: Option<i64>) {
        self.halted.store(paused, Ordering::Relaxed);
        self.order(Order::Pause(paused, until));
    }
    /// Says which version of a conflict has the name. The answer is why it could not be done.
    pub fn resolve(&self, copy: &str, keep: Keep) -> Receiver<Option<Why>> {
        let (tell, answer) = mpsc::channel();
        self.order(Order::Resolve(copy.into(), keep, tell));
        answer
    }
    pub fn answer(&self, answer: Answer) {
        self.order(Order::Answer(answer));
    }
    /// Whether what is in `Status::taken_out` goes to Drive's bin, or stays in Drive and here.
    pub fn taken_out(&self, to_bin: bool) {
        self.order(Order::TakenOut(to_bin));
    }
    pub fn try_again(&self) {
        self.order(Order::TryAgain);
    }
    /// The person moved the folder there. The answer says whether it is the same one.
    pub fn moved_to(&self, folder: &Path) -> Receiver<bool> {
        let (tell, answer) = mpsc::channel();
        self.order(Order::MovedTo(folder.into(), tell));
        answer
    }
    /// Ends syncing for good and answers what is on this computer alone. The files stay.
    pub fn stop(self) -> Vec<Trouble> {
        self.halted.store(true, Ordering::Relaxed);
        let (tell, left) = mpsc::channel();
        self.order(Order::Stop(tell));
        left.recv().unwrap_or_default()
    }
    fn order(&self, order: Order) {
        // Where nobody hears it, the engine has ended.
        let _ = self.tell.send(order);
    }
}
impl Drop for Sync {
    fn drop(&mut self) {
        self.halted.store(true, Ordering::Relaxed);
        self.order(Order::End);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Run {
    engine: Engine,
    orders: Receiver<Order>,
    tell: Sender<Order>,
    shown: Arc<Mutex<Shown>>,
    changed: Box<dyn Fn() + Send>,
    watch: Option<Watch>,
    running: usize,
    /// How many crews there were.
    crews: usize,
    /// The first one whose jobs this engine gave out.
    first: usize,
    pace: Pace,
    /// Who waits for a file that somebody opened.
    asked: Vec<(Id, Sender<Fetched>)>,
    /// The folder that the system was told of last.
    served: Option<PathBuf>,
    /// What the system's own windows show a sign at.
    signs: Signs,
}

/// The signs for the system's own windows. A folder whose bytes are only in Drive has none: its files say it by their name.
fn signs(shown: &Shown, folder: &Path) -> Signs {
    let troubles = shown.status.troubles.iter();
    let troubles = troubles.filter(|trouble| trouble.why.weight() == Weight::Attention);
    let troubles: Vec<&Inner> = troubles
        .filter_map(|trouble| trouble.here.as_ref())
        .collect();
    let places = shown.places.iter().filter(|place| {
        // What still comes is not in step yet.
        place.choice == Choice::Kept && place.amount.coming.files == 0
    });
    let sign = |path: &Inner| {
        let is_in = |trouble: &&&Inner| {
            let rest = trouble.strip_prefix(path.as_str());
            rest.is_some_and(|rest| rest.starts_with('/'))
        };
        match troubles.iter().find(is_in) {
            Some(_) => Sign::Attention,
            None => Sign::InStep,
        }
    };
    let mut signs: Signs = places
        .map(|place| (folder.join(&place.path), sign(&place.path)))
        .collect();
    let some = troubles.iter().take(MOST_SIGNS);
    signs.extend(some.map(|path| (folder.join(path), Sign::Attention)));
    signs
}

/// The threads that carry bytes. They end when the jobs do.
struct Crew {
    jobs: Sender<Job>,
    threads: Vec<JoinHandle<()>>,
    gate: Gate,
}
impl Crew {
    fn new(crew: usize, mut carrier: Carrier, tell: &Sender<Order>) -> Self {
        carrier.gate = Gate::default();
        let (jobs, taken) = mpsc::channel::<Job>();
        let taken = Arc::new(Mutex::new(taken));
        let one = |number| {
            let (carrier, taken, tell) = (carrier.clone(), taken.clone(), tell.clone());
            let thread = thread::Builder::new().name(format!("sync {number}"));
            thread.spawn(move || {
                loop {
                    let job = lock(&taken).recv();
                    let Ok(job) = job else { return };
                    let done = panic::catch_unwind(AssertUnwindSafe(|| carrier.run(job)));
                    let done = match done {
                        Ok(done) => Order::Done(crew, Box::new(done)),
                        Err(fault) => Order::Broken(crew, fault),
                    };
                    if tell.send(done).is_err() {
                        return;
                    }
                }
            })
        };
        let threads = (0..AT_ONCE).filter_map(|number| one(number).ok());
        Self {
            threads: threads.collect(),
            jobs,
            gate: carrier.gate.clone(),
        }
    }
    /// They stop at their next part. One that does not hear from the network any more is left behind: from here on it
    /// changes nothing, and what it says when it comes back is heard where somebody still listens.
    fn end(self) {
        self.gate.shut();
        drop(self.jobs);
        let until = Instant::now() + LEAVING;
        for thread in self.threads {
            while !thread.is_finished() && Instant::now() < until {
                thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

impl Run {
    fn crew(&mut self) -> Crew {
        self.crews += 1;
        Crew::new(self.crews, self.engine.carrier(), &self.tell)
    }

    /// Lets those who give files to others ask for them, and does what the person said before.
    fn begin_nearby(&self) -> Nearby {
        let nearby = self.engine.carrier().nearby;
        let tell = self.tell.clone();
        nearby.finds(Arc::new(move |id| {
            let (answer, given) = mpsc::channel();
            tell.send(Order::Give(id.to_owned(), answer)).ok()?;
            given.recv_timeout(FIND).ok()?
        }));
        let tell = self.tell.clone();
        nearby.tells(Arc::new(move || {
            let _ = tell.send(Order::Gave);
        }));
        let wish = self.engine.known().setting("nearby");
        nearby.want(wish.ok().flatten().unwrap_or_default());
        nearby
    }

    fn live(self) {
        let nearby = self.begin_nearby();
        let files = self.engine.carrier().files;
        if files.has_signs() {
            // Those of a client that had no time to take them away.
            let before = self.engine.known().setting(SIGNS);
            files.signs(&before.ok().flatten().unwrap_or_default(), &Signs::new());
        }
        let signs = self.kept();
        files.signs(&signs, &Signs::new());
        nearby.may(false);
        files.rest();
    }
    /// Runs until the end, and answers with the signs that are left.
    fn kept(mut self) -> Signs {
        loop {
            let mut crew = self.crew();
            self.first = self.crews;
            let ended = panic::catch_unwind(AssertUnwindSafe(|| self.run(&mut crew)));
            if ended.is_err() {
                // A fault of the program: it does not go on with something it does not understand.
                self.engine.carrier().nearby.may(false);
                let mut shown = lock(&self.shown);
                (shown.status.state, shown.status.moving) = (State::Broken, vec![]);
                drop(shown);
                (self.changed)();
            }
            crew.end();
            let stopped = match ended {
                Ok(stopped) => {
                    for order in self.orders.try_iter() {
                        if let Order::Done(crew, outcome) = order
                            && crew >= self.first
                        {
                            self.engine.finish(*outcome);
                        }
                    }
                    stopped
                }
                Err(_) => match self.wait_to_go_on() {
                    Ok(()) => {
                        // What both sides agreed on is on the disk.
                        let Ok(Some(engine)) = self.engine.again() else {
                            return self.signs;
                        };
                        (self.engine, self.running, self.watch) = (engine, 0, None);
                        self.served = None;
                        continue;
                    }
                    Err(stopped) => stopped,
                },
            };
            if let Some(answer) = stopped {
                let _ = answer.send(self.engine.stop().unwrap_or_default());
            }
            return self.signs;
        }
    }

    /// Waits after a fault until the person says to try again. An error is the end, as in `hear`.
    fn wait_to_go_on(&self) -> Result<(), Option<Sender<Vec<Trouble>>>> {
        let mut again = false;
        while !again {
            let orders = self.orders.recv().into_iter();
            for order in orders.chain(self.orders.try_iter()) {
                match order {
                    Order::TryAgain => again = true,
                    Order::Stop(answer) => return Err(Some(answer)),
                    Order::End => return Err(None),
                    Order::Fetch(_, answer) => {
                        let _ = answer.send(Fetched::While(State::Broken));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Answers whom to tell what is left, where syncing ends for good.
    fn run(&mut self, crew: &mut Crew) -> Option<Sender<Vec<Trouble>>> {
        let mut crew_root = self.engine.root().to_owned();
        // Before anything is decided: what stands for a file depends on what the system can do.
        self.serve();
        let mut whole = Instant::now();
        let mut plan = true;
        let mut wake = None;
        // When it was planned last, and how long that took.
        let mut planned = (Instant::now(), Duration::ZERO);
        loop {
            if whole.elapsed() >= self.interval() {
                self.engine.look_at_everything();
                whole = Instant::now();
                plan = true;
            }
            if plan {
                let from = Instant::now();
                let step = self.engine.step();
                planned = (Instant::now(), from.elapsed());
                self.listen();
                self.hand_out(crew);
                self.show();
                if step.again {
                    match self.hear_now() {
                        Ok(_) => continue,
                        Err(stop) => return stop,
                    }
                }
                wake = step.wake_ms;
            }
            let until_wake = wake.map(|wake| Duration::from_millis((wake - clock()).max(0) as u64));
            let mut wait = self.interval().saturating_sub(whole.elapsed());
            wait = wait.min(until_wake.map_or(wait, |wake| wake.min(LOOK)));
            if self.running > 0 {
                wait = wait.min(PROGRESS);
            }
            match self.orders.recv_timeout(wait) {
                // Nothing changes by it, and the one who asked does not wait for long.
                Ok(Order::Give(id, answer)) => {
                    let _ = answer.send(self.engine.gives(&id));
                    plan = false;
                    continue;
                }
                Ok(Order::Gave) => {
                    self.show();
                    plan = false;
                    continue;
                }
                Ok(order) => {
                    let quiet = matches!(order, Order::Done(..));
                    if let Err(stop) = self.hear(order) {
                        return stop;
                    }
                    if !quiet {
                        // A program that saves, or a folder that is copied, says many things in a row.
                        thread::sleep(TOGETHER);
                    }
                    if let Err(stop) = self.hear_now() {
                        return stop;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return None,
            }
            if crew_root != self.engine.root() {
                // The person said where the folder is now.
                crew_root = self.engine.root().to_owned();
                let next = self.crew();
                std::mem::replace(crew, next).end();
            }
            self.hand_out(crew);
            let due = wake.is_some_and(|wake| wake <= clock());
            // What a person just saved does not wait for ten thousand files that came before it. But looking at
            // everything takes time as well, which those who carry bytes wait for.
            let rest = BETWEEN.max(planned.1 * SHARE);
            let is_busy = self.running > 0 || self.engine.queued();
            let may = !is_busy || planned.0.elapsed() >= rest;
            plan = may && (due || !is_busy || self.engine.has_news());
            if !plan {
                self.show();
            }
        }
    }

    fn interval(&self) -> Duration {
        if self.watch.is_some() {
            EVERYTHING
        } else {
            UNWATCHED
        }
    }

    /// Watches the folder, and again after it was gone.
    fn listen(&mut self) {
        let gone = matches!(
            self.engine.status().state,
            State::Asking(Question::FolderGone)
        );
        if gone {
            (self.watch, self.served) = (None, None);
            self.engine.carrier().files.rest();
            return;
        }
        self.serve();
        if self.watch.is_none() {
            let tell = self.tell.clone();
            self.watch = watch(self.engine.root(), move |paths| {
                let _ = tell.send(Order::Here(paths));
            });
            if self.watch.is_some() {
                // What happened before it listened.
                self.engine.changed_here(None);
            }
        }
    }

    /// Lets the system ask for bytes that are only in Drive, where it can.
    fn serve(&mut self) {
        if self.served.as_deref() == Some(self.engine.root()) {
            return;
        }
        let (carrier, tell) = (self.engine.carrier(), self.tell.clone());
        if carrier.files.look(self.engine.root()).is_err() {
            return;
        }
        let service = Service {
            remote: carrier.remote,
            pace: carrier.pace,
            nearby: carrier.nearby,
            moving: carrier.moving,
            tell: Arc::new(move |opened| {
                let _ = tell.send(Order::Opened(opened));
            }),
        };
        // Where it cannot, small files with names of their own stand for those that are only in Drive.
        let _ = carrier.files.serve(self.engine.root(), service);
        self.served = Some(self.engine.root().to_owned());
    }

    /// Tells who waits for a file what became of it.
    fn answer_asked(&mut self) {
        let (engine, state) = (&self.engine, &self.engine.status().state);
        self.asked.retain(|(id, answer)| {
            let Some(fetched) = engine.fetched(id, state) else {
                return true;
            };
            let _ = answer.send(fetched);
            false
        });
    }

    /// Everything that was said so far. An error is the end, with whom to tell what is left.
    fn hear_now(&mut self) -> Result<(), Option<Sender<Vec<Trouble>>>> {
        while let Ok(order) = self.orders.try_recv() {
            self.hear(order)?;
        }
        Ok(())
    }

    fn hear(&mut self, order: Order) -> Result<(), Option<Sender<Vec<Trouble>>>> {
        // Where the store cannot be written, the next step says so.
        let _ = match order {
            Order::Here(paths) => {
                self.engine.changed_here(paths.as_deref());
                Ok(())
            }
            Order::There(id) => {
                self.engine.changed_there(id.as_deref());
                Ok(())
            }
            // From before a fault, which this engine knows nothing of.
            Order::Done(crew, _) | Order::Broken(crew, _) if crew < self.first => Ok(()),
            Order::Done(_, outcome) => {
                self.running -= 1;
                self.engine.finish(*outcome);
                Ok(())
            }
            Order::Keep(id) => self.engine.keep(&id),
            Order::Leave(id) => self.engine.leave(&id),
            Order::LeaveOut(id) => self.engine.leave_out(&id),
            Order::TakeIn(id) => self.engine.take_in(&id),
            Order::Choose(id, choice) => self.engine.choose(&id, choice),
            Order::FreeUp(id) => self.engine.free_up(&id),
            Order::Fetch(id, answer) => {
                self.engine.open_up(&id);
                self.asked.push((id, answer));
                Ok(())
            }
            Order::Opened(Opened::Here(path)) => {
                // Windows says every name in full, and the folder may be known by a short one, like "RUNNER~1".
                let is_inside = path.starts_with(self.engine.root());
                let paths = [path];
                self.engine
                    .changed_here(is_inside.then_some(paths.as_slice()));
                Ok(())
            }
            Order::Opened(Opened::Overtaken(id)) => {
                self.engine.changed_there(Some(&id));
                Ok(())
            }
            Order::Inside(folder, answer) => {
                let _ = answer.send(self.engine.inside(&folder));
                Ok(())
            }
            Order::About(ids, answer) => {
                let _ = answer.send(self.engine.about(&ids));
                Ok(())
            }
            Order::WhereIs(id, answer) => {
                let way = self.engine.way_to(&id);
                let _ = answer.send(on_disk(self.engine.root(), &way));
                Ok(())
            }
            Order::Ignore(rules) => self.engine.ignore(&rules),
            Order::Limit(limits) => self.engine.limit(limits),
            Order::Resolve(copy, keep, answer) => self.resolve(&copy, keep, &answer),
            Order::TakenOut(to_bin) => self.engine.answer_taken_out(to_bin),
            Order::Pause(paused, until) => {
                self.engine.look_at_everything();
                self.engine.pause_until(paused, until)
            }
            Order::Nearby(on) => {
                let before: Option<Wish> = self.engine.known.setting("nearby").ok().flatten();
                let wish = match before {
                    Some(wish) if !wish.computer.is_empty() => Wish { on, ..wish },
                    _ => Wish::new(on),
                };
                self.engine.carrier.nearby.want(wish.clone());
                self.engine.known.set("nearby", &wish)
            }
            Order::Give(id, answer) => {
                let _ = answer.send(self.engine.gives(&id));
                Ok(())
            }
            // It is shown once all that was said is heard.
            Order::Gave => Ok(()),
            Order::Answer(answer) => self.engine.answer(answer),
            Order::TryAgain => {
                self.engine.try_again();
                Ok(())
            }
            Order::MovedTo(folder, answer) => {
                (self.watch, self.served) = (None, None);
                self.engine.moved_to(&folder).map(|same| {
                    let _ = answer.send(same);
                })
            }
            Order::Stop(answer) => return Err(Some(answer)),
            Order::End => return Err(None),
            Order::Broken(_, fault) => panic::resume_unwind(fault),
        };
        Ok(())
    }

    fn resolve(
        &mut self,
        copy: &str,
        keep: Keep,
        answer: &Sender<Option<Why>>,
    ) -> Result<(), Fault> {
        let why = self.engine.resolve(copy, keep)?;
        let _ = answer.send(why);
        Ok(())
    }

    fn hand_out(&mut self, crew: &Crew) {
        while self.running < AT_ONCE
            && let Some(job) = self.engine.next_job()
        {
            self.running += 1;
            let _ = crew.jobs.send(job);
        }
    }

    /// Puts a sign at every folder that is always kept here, and at what the person is to look at.
    fn sign(&mut self, shown: &Shown) {
        if !self.engine.carrier().files.has_signs() {
            return;
        }
        let signs = signs(shown, &self.engine.carrier().root);
        if signs != self.signs {
            // What cannot be written down stays until the client ends in good order.
            let _ = self.engine.remember(SIGNS, &signs);
            self.engine.carrier().files.signs(&self.signs, &signs);
            self.signs = signs;
        }
    }

    fn show(&mut self) {
        self.answer_asked();
        let status = self.engine.status();
        let nearby = &self.engine.carrier.nearby;
        nearby.may(matches!(
            status.state,
            State::Looking | State::Working | State::Even
        ));
        let nearby = nearby.shown();
        let went = self.engine.carrier().pace.went();
        if self.running > 0 {
            self.pace.note(Instant::now(), went, self.engine.carried());
        } else {
            self.pace.rest();
        }
        let left = status.left.up + status.left.down;
        let time = self.pace.left(left, status.waiting as u64);
        let place = |id: &Id| Place {
            id: id.clone(),
            name: self.engine.name_of(id),
            is_folder: self.engine.is_folder(id),
            path: self.engine.way_to(id),
            choice: self.engine.choice(id),
            amount: self.engine.amount(id),
        };
        let mut chosen: Vec<Place> = self.engine.choices().map(|(id, _)| place(id)).collect();
        chosen.sort_by(|one, other| (&one.name, &one.id).cmp(&(&other.name, &other.id)));
        let now = Shown {
            folder: self.engine.root().to_owned(),
            places: self.engine.places().iter().map(place).collect(),
            without: self.engine.without().iter().map(place).collect(),
            chosen,
            ignored: self.engine.ignored().to_vec(),
            limits: self.engine.limits(),
            speed: self.pace.bytes_a_second(),
            seconds_left: time.map(|time| time.as_secs()),
            unsent: self.engine.unsent(),
            happened: self.engine.known().history(LATELY),
            passed: self.engine.passed().iter().take(LATELY).cloned().collect(),
            nearby,
            status,
        };
        self.sign(&now);
        let mut shown = lock(&self.shown);
        if *shown != now {
            *shown = now;
            drop(shown);
            (self.changed)();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{Trouble, Why};
    use crate::{first::Much, stand::Amount};

    #[test]
    fn signs_stand_at_what_is_kept_and_at_what_waits_for_the_person() {
        let place = |path: &str, choice, coming| Place {
            id: path.into(),
            name: path.into(),
            is_folder: true,
            path: path.into(),
            choice,
            amount: Amount {
                coming: Much {
                    files: coming,
                    bytes: 0,
                },
                ..Amount::default()
            },
        };
        let trouble = |path: &str, is_here: bool, why| Trouble {
            path: path.into(),
            id: None,
            here: is_here.then(|| path.into()),
            why,
        };
        let mut shown = Shown {
            places: vec![
                place("Mine", Choice::Kept, 0),
                place("Team", Choice::Kept, 0),
                place("Teams", Choice::Kept, 1),
                place("Films", Choice::Fetched, 0),
            ],
            ..Shown::default()
        };
        shown.status.troubles = vec![
            trouble("Team/Big.mov", true, Why::TooLarge(None)),
            trouble("Mine/open.txt", true, Why::InUse),
            trouble("Mine/far.txt", false, Why::DiskFull),
        ];
        let found = signs(&shown, Path::new("/ows"));
        let expected = [
            ("/ows/Mine", Sign::InStep),
            ("/ows/Team", Sign::Attention),
            ("/ows/Team/Big.mov", Sign::Attention),
        ];
        let expected = expected.map(|(path, sign)| (PathBuf::from(path), sign));
        assert_eq!(found, Signs::from(expected));
    }
}
