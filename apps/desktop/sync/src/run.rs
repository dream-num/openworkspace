//! The engine at work: one thread that decides and is the only one to change anything, and a few that carry bytes.
//! It sleeps until the system, Drive or the person says something, or until the time the engine named.

use crate::{
    carry::{Carrier, Gate, Job, Outcome},
    disk::Disk,
    drive::Drive,
    engine::{Engine, Options, Words},
    files::Files,
    first::{self, First},
    folder::Unfit,
    known::{Fault, Happened, Known},
    pace::{Limits, Pace},
    remote::{Id, Remote},
    report::{Answer, Keep, Passed, State, Status, Trouble, Why},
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
/// While files are on their way, what is new is planned this long after the last time, and never for more than a tenth
/// of the time: a folder with a hundred thousand files takes a while to look through.
const BETWEEN: Duration = Duration::from_secs(1);
const SHARE: u32 = 10;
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
    Ignore(Vec<String>),
    Limit(Limits),
    Pause(bool, Option<i64>),
    Answer(Answer),
    Resolve(String, Keep, Sender<Option<Why>>),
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
}

/// What the interface shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub folder: PathBuf,
    /// The folders of Drive that are kept here.
    pub places: Vec<Place>,
    /// Those in them that are only in Drive.
    pub without: Vec<Place>,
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
    /// takes a folder that has files in it already.
    pub fn begin(
        self,
        folder: &Path,
        places: &[Id],
        without: &[Id],
        merge: bool,
        changed: impl Fn() + Send + 'static,
    ) -> Result<Sync, Unfit> {
        let mut engine = Engine::found(self.options()?, folder, merge)?;
        for place in places {
            engine.keep(place).map_err(Unfit::Store)?;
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
    /// Keeps out what has one of these names, as `ignore.rs` reads them.
    pub fn ignore(&self, rules: Vec<String>) {
        self.order(Order::Ignore(rules));
    }
    pub fn limit(&self, limits: Limits) {
        self.order(Order::Limit(limits));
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

    fn live(mut self) {
        loop {
            let mut crew = self.crew();
            self.first = self.crews;
            let ended = panic::catch_unwind(AssertUnwindSafe(|| self.run(&mut crew)));
            if ended.is_err() {
                // A fault of the program: it does not go on with something it does not understand.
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
                            return;
                        };
                        (self.engine, self.running, self.watch) = (engine, 0, None);
                        continue;
                    }
                    Err(stopped) => stopped,
                },
            };
            if let Some(answer) = stopped {
                let _ = answer.send(self.engine.stop().unwrap_or_default());
            }
            return;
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
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Answers whom to tell what is left, where syncing ends for good.
    fn run(&mut self, crew: &mut Crew) -> Option<Sender<Vec<Trouble>>> {
        let mut crew_root = self.engine.root().to_owned();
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
            State::Asking(crate::report::Question::FolderGone)
        );
        if gone {
            self.watch = None;
        } else if self.watch.is_none() {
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
            Order::Ignore(rules) => self.engine.ignore(&rules),
            Order::Limit(limits) => self.engine.limit(limits),
            Order::Resolve(copy, keep, answer) => self.resolve(&copy, keep, &answer),
            Order::Pause(paused, until) => {
                self.engine.look_at_everything();
                self.engine.pause_until(paused, until)
            }
            Order::Answer(answer) => self.engine.answer(answer),
            Order::TryAgain => {
                self.engine.try_again();
                Ok(())
            }
            Order::MovedTo(folder, answer) => {
                self.watch = None;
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

    fn show(&mut self) {
        let status = self.engine.status();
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
        };
        let now = Shown {
            folder: self.engine.root().to_owned(),
            places: self.engine.places().iter().map(place).collect(),
            without: self.engine.without().iter().map(place).collect(),
            ignored: self.engine.ignored().to_vec(),
            limits: self.engine.limits(),
            speed: self.pace.bytes_a_second(),
            seconds_left: time.map(|time| time.as_secs()),
            unsent: self.engine.unsent(),
            happened: self.engine.known().history(LATELY),
            passed: self.engine.passed().iter().take(LATELY).cloned().collect(),
            status,
        };
        let mut shown = lock(&self.shown);
        if *shown != now {
            *shown = now;
            drop(shown);
            (self.changed)();
        }
    }
}
