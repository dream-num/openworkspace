//! The workspace on this computer (docs/decisions/0154) as the person meets it: what it takes, how far it is, whether it
//! runs, and why it does not. Team access can keep an accounts workspace running after the client quits.

use gpui::{App, Context, Entity, EventEmitter, Global, SharedString, Task, prelude::*};
use ows_client::{Address, CallError, Client};
use ows_computer::local::{self, Failed, Held, Local, Offer, Running, Step};
use ows_ui::{texts::Given, when::size, work};
use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

pub mod part;
pub use ows_computer::local::{Access, Maintenance};

/// How often what is done is looked at.
const LOOKS: Duration = Duration::from_millis(200);
/// How often a workspace that runs is looked at, and how long it has to have run to be started again by itself.
const WATCHES: Duration = Duration::from_secs(3);
const STOOD: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// It does not run. Whether there is one says `is_here`.
    Still,
    /// Looking up what can be had.
    Asking,
    Offered(Offer),
    /// On its way to run. `part` is of the whole way, in hundredths.
    Under {
        stage: Stage,
        part: u64,
    },
    Runs(Address),
    Failed(Trouble),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Fetching {
        had: u64,
        size: u64,
        /// About how many seconds are left, once that can be told.
        left: Option<u64>,
    },
    Placing,
    Starting,
    Sample,
    Maintenance(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    /// The text's id.
    pub text: &'static str,
    /// What the text names: a size, or what the program said.
    pub names: String,
}

/// It answers now, and the person has not been there yet since they asked for it.
#[derive(Clone, Debug)]
pub struct Ready(pub Address);

pub struct Here {
    pub state: State,
    pub access: Access,
    /// What is here takes this much of the disk. None until it was looked up.
    pub held: Option<Held>,
    /// The version that is here, where there is one.
    version: Option<String>,
    has_data: bool,
    sharing: bool,
    /// Whether this build of the client can have one.
    offered: bool,
    place: Local,
    client: Client,
    /// Whoever has this starts it or ends it: one waits until the other is done.
    running: Arc<Mutex<Option<Running>>>,
    /// Raised where the person wants no more of what is under way.
    stop: Arc<AtomicBool>,
    began: Instant,
    work: Option<Task<()>>,
}
impl EventEmitter<Ready> for Here {}

/// Where it lies. A test or a walk never finds the one of whoever runs it.
fn place() -> Local {
    if cfg!(any(test, feature = "testing")) {
        let own = format!("ows local {}", std::process::id());
        return Local::at(std::env::temp_dir().join(own));
    }
    Local::of_this_computer()
}

struct Kept(Entity<Here>);
impl Global for Kept {}

/// What the person's work is done in, on the way of the one that is made.
#[derive(Clone, Default)]
struct Way(Arc<WayInner>);
#[derive(Default)]
struct WayInner {
    stage: AtomicU64,
    done: AtomicU64,
}
const FETCHES: u64 = 0;
const PLACES: u64 = 1;
const STARTS: u64 = 2;
const SAMPLES: u64 = 3;
impl Way {
    fn is(&self, stage: u64, done: u64) {
        self.0.done.store(done, Ordering::Relaxed);
        self.0.stage.store(stage, Ordering::Relaxed);
    }
}

/// How far the whole way is, in hundredths: what takes longest has the longest part of the bar.
fn part_of(stage: u64, done: u64, size: u64) -> u64 {
    let of = |begin: u64, length: u64| begin + length * done.min(size) / size.max(1);
    match stage {
        FETCHES => of(0, 70),
        PLACES => of(70, 20),
        STARTS => 91,
        _ => 95,
    }
}

impl Here {
    /// The one of this computer.
    pub fn of(cx: &mut App) -> Entity<Self> {
        if let Some(here) = cx.try_global::<Kept>() {
            return here.0.clone();
        }
        Self::begin(place(), cx)
    }
    /// The same in another folder, for a walk through the client.
    pub fn begin(place: Local, cx: &mut App) -> Entity<Self> {
        let here = cx.new(|_| {
            let mut this = Self {
                state: State::Still,
                access: Access::Personal,
                held: None,
                version: None,
                has_data: false,
                sharing: false,
                offered: local::offered(),
                place,
                client: Client::default(),
                running: Arc::default(),
                stop: Arc::default(),
                began: Instant::now(),
                work: None,
            };
            this.look();
            this
        });
        cx.set_global(Kept(here.clone()));
        here
    }

    /// Whether this client can have one at all, or has one.
    pub fn is_offered(&self) -> bool {
        self.offered || self.is_here()
    }
    pub fn is_here(&self) -> bool {
        self.version.is_some()
    }
    /// It is being taken off, which takes some seconds: it ends first, and has thousands of files.
    pub fn is_going(&self) -> bool {
        matches!(
            self.state,
            State::Under {
                stage: Stage::Maintenance(_),
                ..
            }
        )
    }
    /// Work of the person's in it is here, also where the program is not.
    pub fn has_data(&self) -> bool {
        self.has_data
    }
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }
    /// The client is newer than the program that is here.
    pub fn is_old(&self) -> bool {
        self.version()
            .is_some_and(|here| here != ows_client::VERSION)
    }
    pub fn is_under_way(&self) -> bool {
        matches!(self.state, State::Asking | State::Under { .. })
    }
    pub fn sharing(&self) -> bool {
        self.place.sharing()
    }
    fn running_now(&self) -> bool {
        matches!(self.state, State::Runs(_)) || self.place.has_host()
    }

    fn look(&mut self) {
        let here = self.place.here();
        self.version = here.map(|here| here.version.to_string());
        self.has_data = self.place.has_data();
        self.sharing = self.place.sharing();
    }

    /// Adds up what it takes, which looks at every file.
    pub fn weigh(&mut self, cx: &mut Context<Self>) {
        let place = self.place.clone();
        let held = work::aside(move || place.held());
        cx.spawn(async move |this, cx| {
            let Ok(held) = held.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.held = Some(held);
                cx.notify();
            });
        })
        .detach();
    }

    fn be(&mut self, state: State, cx: &mut Context<Self>) {
        if self.state != state {
            self.state = state;
            cx.notify();
        }
    }
    fn fail(&mut self, error: Failed, cx: &mut Context<Self>) {
        self.look();
        let state = match trouble(error) {
            Some(trouble) => State::Failed(trouble),
            None => State::Still,
        };
        self.be(state, cx);
    }

    /// Looks up what can be had, so that the person knows what it takes before anything is fetched.
    pub fn ask(&mut self, cx: &mut Context<Self>) {
        if self.is_under_way() {
            return;
        }
        self.be(State::Asking, cx);
        let (place, client) = (self.place.clone(), self.client.clone());
        let offer = work::aside(move || place.offer(&client));
        self.work = Some(cx.spawn(async move |this, cx| {
            let offer = offer.await.unwrap_or(Err(Failed::Stopped));
            let _ = this.update(cx, |this, cx| match offer {
                Ok(offer) => this.be(State::Offered(offer), cx),
                Err(error) => this.fail(error, cx),
            });
        }));
    }

    /// Fetches what is offered, puts it in its place and starts it where it `runs` after that. `sample` fills a new one
    /// with a company.
    pub fn get(
        &mut self,
        sample: bool,
        runs: bool,
        language: &'static str,
        zone: String,
        cx: &mut Context<Self>,
    ) {
        let State::Offered(offer) = self.state.clone() else {
            return;
        };
        let (place, client, running) = (
            self.place.clone(),
            self.client.clone(),
            self.running.clone(),
        );
        self.goes(Some(offer.size), cx, move |way, stop| {
            let goes_on = || !stop.load(Ordering::Relaxed);
            place.fetch(&client, &offer, |had| {
                way.is(FETCHES, had);
                goes_on()
            })?;
            let mut running = running.lock().unwrap_or_else(PoisonError::into_inner);
            // The old one has its files open.
            drop(running.take());
            place.install(&offer, sample, |done| {
                way.is(PLACES, done);
                goes_on()
            })?;
            if !runs {
                return Ok(None);
            }
            run(&place, &mut running, language, &zone, way, stop).map(Some)
        });
    }

    /// Fetches the program of this version of the client in place of the one that is here. What was made in it stays, and
    /// `runs` says whether it is started after that.
    pub fn renew(
        &mut self,
        runs: bool,
        language: &'static str,
        zone: String,
        cx: &mut Context<Self>,
    ) {
        if self.is_under_way() {
            return;
        }
        self.be(State::Asking, cx);
        let (place, client) = (self.place.clone(), self.client.clone());
        let offer = work::aside(move || place.offer(&client));
        self.work = Some(cx.spawn(async move |this, cx| {
            let offer = offer.await.unwrap_or(Err(Failed::Stopped));
            let _ = this.update(cx, |this, cx| match offer {
                Ok(offer) => {
                    this.state = State::Offered(offer);
                    this.get(false, runs, language, zone, cx);
                }
                Err(error) => this.fail(error, cx),
            });
        }));
    }

    /// Starts the one that is here.
    pub fn start(&mut self, language: &'static str, zone: String, cx: &mut Context<Self>) {
        if self.is_under_way() {
            return;
        }
        let (place, running) = (self.place.clone(), self.running.clone());
        self.goes(None, cx, move |way, stop| {
            way.is(STARTS, 0);
            let mut running = running.lock().unwrap_or_else(PoisonError::into_inner);
            run(&place, &mut running, language, &zone, way, stop).map(Some)
        });
    }

    /// Does the work, and says how far it is.
    fn goes(
        &mut self,
        size: Option<u64>,
        cx: &mut Context<Self>,
        does: impl FnOnce(&Way, &AtomicBool) -> Result<Option<(Address, Access)>, Failed>
        + Send
        + 'static,
    ) {
        let (way, stop) = (Way::default(), Arc::new(AtomicBool::new(false)));
        self.stop = stop.clone();
        self.began = Instant::now();
        let stage = match size {
            Some(size) => Stage::Fetching {
                had: 0,
                size,
                left: None,
            },
            None => Stage::Starting,
        };
        self.be(State::Under { stage, part: 0 }, cx);
        let told = way.clone();
        let mut done = work::apart(move || does(&told, &stop));
        let size = size.unwrap_or(1);
        self.work = Some(cx.spawn(async move |this, cx| {
            let (began, mut first) = (Instant::now(), None);
            let ended = loop {
                match done.try_recv() {
                    Ok(Some(ended)) => break ended,
                    Ok(None) => {}
                    Err(_) => break Err(Failed::Stopped),
                }
                cx.background_executor().timer(LOOKS).await;
                let at = way.0.stage.load(Ordering::Relaxed);
                let had = way.0.done.load(Ordering::Relaxed);
                let stage = match at {
                    FETCHES => {
                        // What an earlier try had fetched says nothing about how fast it goes now.
                        let first = *first.get_or_insert(had);
                        let left =
                            left(had - first.min(had), size - had.min(size), began.elapsed());
                        Stage::Fetching { had, size, left }
                    }
                    PLACES => Stage::Placing,
                    STARTS => Stage::Starting,
                    _ => Stage::Sample,
                };
                let part = part_of(at, had, size);
                let state = State::Under { stage, part };
                if this.update(cx, |this, cx| this.be(state, cx)).is_err() {
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| match ended {
                Ok(None) => {
                    this.look();
                    this.be(State::Still, cx);
                }
                Ok(Some((address, access))) => {
                    this.access = access;
                    this.look();
                    this.held = None;
                    this.began = Instant::now();
                    this.be(State::Runs(address.clone()), cx);
                    cx.emit(Ready(address));
                    this.watch(cx);
                }
                Err(error) => this.fail(error, cx),
            });
        }));
    }

    /// Notices where it ended by itself, and starts it again once: at the same address, so that whoever is in it goes
    /// on after a moment.
    fn watch(&mut self, cx: &mut Context<Self>) {
        self.work = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(WATCHES).await;
                let Ok(ended) = this.update(cx, |this, cx| {
                    let sharing = this.place.sharing();
                    if this.sharing != sharing {
                        this.sharing = sharing;
                        cx.notify();
                    }
                    let mut running = this.running.try_lock().ok()?;
                    Some(running.as_mut().is_none_or(Running::has_ended))
                }) else {
                    return;
                };
                if ended != Some(true) {
                    continue;
                }
                let _ = this.update(cx, |this, cx| {
                    let stood = this.began.elapsed() > STOOD;
                    this.be(State::Still, cx);
                    if stood {
                        let language = ows_ui::Words::language(&**cx).tag();
                        return this.start(language, zone(), cx);
                    }
                    let names = String::new();
                    let text = "shell.local.error.ended";
                    this.be(State::Failed(Trouble { text, names }), cx);
                });
                return;
            }
        }));
    }

    /// The person wants no more of what is under way. What was fetched so far is kept, and a next try goes on there.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.stop.store(true, Ordering::Relaxed);
        if matches!(self.state, State::Runs(_)) {
            return;
        }
        self.work = None;
        // It may have been about to run.
        self.end();
        self.look();
        self.be(State::Still, cx);
    }

    /// It ends, because another workspace is open now.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, State::Runs(_)) {
            self.access = Access::Personal;
            self.work = None;
            self.end();
            self.be(State::Still, cx);
        }
    }
    fn end(&self) {
        let running = self.running.clone();
        std::thread::spawn(move || {
            let mut running = running.lock().unwrap_or_else(PoisonError::into_inner);
            drop(running.take());
        });
    }

    /// All operations wait for the server's own lock. Cancel its restart watcher before asking it to exit.
    pub fn maintain(&mut self, action: Maintenance, cx: &mut Context<Self>) -> Task<bool> {
        if self.is_under_way() {
            return Task::ready(false);
        }
        let stage = Stage::Maintenance(match action {
            Maintenance::Stop => "shell.local.stopping",
            Maintenance::Backup(_) => "shell.local.backingUp",
            Maintenance::Remove { .. } => "shell.local.removing",
        });
        self.stop.store(true, Ordering::Relaxed);
        self.work = None;
        self.access = Access::Personal;
        let (place, running) = (self.place.clone(), self.running.clone());
        let result = work::apart(move || {
            let mut running = running.lock().unwrap_or_else(PoisonError::into_inner);
            drop(running.take());
            place.maintain(&action)
        });
        self.be(State::Under { stage, part: 0 }, cx);
        cx.spawn(async move |this, cx| {
            let result = result
                .await
                .unwrap_or_else(|_| Err(std::io::ErrorKind::Interrupted.into()));
            this.update(cx, |this, cx| {
                this.held = None;
                if let Err(error) = result {
                    this.fail(Failed::Computer(error), cx);
                    return false;
                }
                this.look();
                this.be(State::Still, cx);
                this.weigh(cx);
                true
            })
            .unwrap_or(false)
        })
    }

    #[cfg(feature = "testing")]
    pub fn pretend(state: State, version: Option<&str>, cx: &mut App) {
        Self::of(cx).update(cx, |this, cx| {
            this.version = version.map(str::to_owned);
            this.has_data = version.is_some();
            this.offered = true;
            this.state = state;
            cx.notify();
        });
    }
}

fn run(
    place: &Local,
    running: &mut Option<Running>,
    language: &str,
    zone: &str,
    way: &Way,
    stop: &AtomicBool,
) -> Result<(Address, Access), Failed> {
    if let Some(running) = running.as_mut()
        && !running.has_ended()
    {
        return Ok((running.address().clone(), running.access.clone()));
    }
    way.is(STARTS, 0);
    let mut started = place.start(language, zone, |step| {
        way.is(
            if step == Step::Sample {
                SAMPLES
            } else {
                STARTS
            },
            0,
        );
        !stop.load(Ordering::Relaxed)
    })?;
    if stop.load(Ordering::Relaxed) {
        return Err(Failed::Stopped);
    }
    let address = started.address().clone();
    let access = if matches!(started.access, Access::Setup(_)) {
        std::mem::replace(&mut started.access, Access::SignIn)
    } else {
        started.access.clone()
    };
    *running = Some(started);
    Ok((address, access))
}

/// How far it is, in words.
pub fn far(stage: &Stage, language: ows_ui::Language) -> SharedString {
    let (had, of, left) = match stage {
        Stage::Fetching {
            had,
            size: of,
            left,
        } => (*had, *of, *left),
        Stage::Placing => return language.text("shell.local.placing"),
        Stage::Starting => return language.text("shell.local.startsUp"),
        Stage::Sample => return language.text("shell.local.sampling"),
        Stage::Maintenance(_) => return SharedString::default(),
    };
    let sizes = [
        ("had", Given::from(size(had as i64))),
        ("size", size(of as i64).into()),
    ];
    let far = language.text_with("shell.local.fetched", &sizes);
    let Some(left) = left else { return far };
    let left = [("minutes", Given::Count(left.div_ceil(60) as i64))];
    let left = language.text_with("shell.local.left", &left);
    format!("{far} \u{b7} {left}").into()
}

/// The time zone of this computer, by its name.
pub fn zone() -> String {
    let zone = ows_ui::when::Clock::new(ows_ui::Language::English).zone;
    zone.iana_name().unwrap_or("UTC").to_owned()
}

/// About how many seconds are left, once it has gone on for long enough to tell.
fn left(came: u64, missing: u64, took: Duration) -> Option<u64> {
    let took = took.as_secs_f64();
    (took > 3. && came > 0).then(|| (missing as f64 * took / came as f64).ceil() as u64)
}

fn trouble(error: Failed) -> Option<Trouble> {
    let (text, names) = match error {
        Failed::Stopped => return None,
        Failed::Call(CallError::Offline) => ("shell.local.error.unreachable", String::new()),
        Failed::Call(_) | Failed::Missing => ("shell.local.error.missing", String::new()),
        Failed::Altered => ("shell.local.error.altered", String::new()),
        Failed::Full { needs } => (
            "shell.local.error.full",
            size(needs.min(i64::MAX as u64) as i64),
        ),
        Failed::Data => ("shell.local.error.data", String::new()),
        Failed::Computer(error) => ("shell.local.error.computer", error.to_string()),
        Failed::Ended(said) => ("shell.local.error.ended", said),
    };
    Some(Trouble { text, names })
}

/// What is said of the trouble, in the language of whoever asks.
pub fn said(trouble: &Trouble, language: ows_ui::Language) -> SharedString {
    language.text_with(trouble.text, &[("reason", trouble.names.as_str().into())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_goes_one_way() {
        let size = 200;
        let way = [
            part_of(FETCHES, 0, size),
            part_of(FETCHES, 100, size),
            part_of(FETCHES, 200, size),
            part_of(PLACES, 10, size),
            part_of(PLACES, 200, size),
            part_of(STARTS, 0, size),
            part_of(SAMPLES, 0, size),
        ];
        assert_eq!(way, [0, 35, 70, 71, 90, 91, 95]);
        assert_eq!(part_of(STARTS, 0, 1), 91);
    }

    #[test]
    fn the_time_that_is_left_is_told_once_it_is_known() {
        assert_eq!(left(0, 100, Duration::from_secs(9)), None);
        assert_eq!(left(10, 100, Duration::from_secs(1)), None);
        assert_eq!(left(50, 100, Duration::from_secs(10)), Some(20));
    }
}
