//! The way of a camera's pictures through an effect. Two threads of its own do the work, one that looks for the person
//! and one that draws, so that neither the camera, nor the call, nor the window waits for it. Where they are slower than
//! the camera, pictures are left out and never pile up.
//!
//! No picture leaves here as it came. What becomes of one is decided in `course`, and nothing but [`Mixer::draw`] and
//! [`ground`] writes on what is handed on.

use crate::{
    course::{Course, Show},
    effects::{Effects, State},
    mix::{Mixer, ground},
    model::Network,
    picture::{Canvas, Picture, SEEN, Sample},
};
use std::{
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel},
    },
    thread,
    time::{Duration, Instant},
};

/// Hands on a picture of this size, which is drawn where it will be read.
pub type Outlet = dyn Fn((usize, usize), &mut dyn FnMut(Canvas)) + Send + Sync;
/// Looks at 256 by 144 points and says of each how surely it shows a person.
pub type Eye = Box<dyn FnMut(&Sample) -> Vec<f32> + Send>;
/// Makes one, or says why there is none. It is asked on a thread of its own.
pub type Open = dyn Fn() -> Result<Eye, String> + Send + Sync;

const MODEL: &[u8] = include_bytes!("../../../../modules/meet/client/call/selfie-landscape.tflite");

/// A picture that is looked at waits this long for its own mask, so that the person does not run ahead of it. Where the
/// network is slower, the mask before is used.
const WAIT: Duration = Duration::from_millis(12);
/// How often somebody looks whether the network still answers, while no picture comes.
const LOOK: Duration = Duration::from_millis(500);

/// The one there is: the network the page has as well.
pub fn eye() -> Result<Eye, String> {
    let network = Network::read(MODEL)?;
    let mut room = network.room();
    Ok(Box::new(move |sample| {
        network.run(&mut room, |takes| sample.fill(takes)).to_vec()
    }))
}

pub struct Stage {
    effects: Effects,
    open: Arc<Open>,
    outlet: Arc<Outlet>,
    running: Mutex<Option<Running>>,
}

/// The threads of one turn. They end by themselves once this is dropped, and nobody waits for that.
struct Running {
    turn: u64,
    slot: Arc<Slot>,
    effects: Effects,
    id: u64,
}
impl Drop for Running {
    fn drop(&mut self) {
        self.effects.leave(self.id);
        self.slot.kept().over = true;
        self.slot.came.notify_all();
    }
}

/// The newest picture, until it is drawn.
#[derive(Default)]
struct Slot {
    kept: Mutex<Waiting>,
    came: Condvar,
}
#[derive(Default)]
struct Waiting {
    picture: Option<Picture>,
    /// What was drawn already, to be written over.
    spare: Vec<Picture>,
    over: bool,
}
impl Slot {
    fn kept(&self) -> MutexGuard<'_, Waiting> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn over(&self) -> bool {
        self.kept().over
    }
    /// Waits for a picture, though not long. Nothing at all means that it is over.
    fn next(&self) -> Option<Option<Picture>> {
        let kept = self.kept();
        let none = |waiting: &mut Waiting| waiting.picture.is_none() && !waiting.over;
        let waited = self.came.wait_timeout_while(kept, LOOK, none);
        let mut kept = waited.unwrap_or_else(PoisonError::into_inner).0;
        (!kept.over).then(|| kept.picture.take())
    }
}

impl Stage {
    pub fn new(effects: Effects, outlet: Arc<Outlet>) -> Self {
        Self::with(effects, Arc::new(eye), outlet)
    }
    /// With another eye than [`eye`], for a test of what is slow or does not work.
    pub fn with(effects: Effects, open: Arc<Open>, outlet: Arc<Outlet>) -> Self {
        Self {
            effects,
            open,
            outlet,
            running: Mutex::default(),
        }
    }

    /// Whether something stands behind the person now. If not, their picture goes its own way.
    pub fn on(&self) -> bool {
        let on = self.effects.on();
        if !on {
            self.running().take();
        }
        on
    }

    fn running(&self) -> MutexGuard<'_, Option<Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes a picture of the camera, which `fill` writes, and returns at once.
    pub fn put(&self, size: (usize, usize), fill: impl FnOnce(Canvas)) {
        let Some((_, turn)) = self.effects.chosen() else {
            return;
        };
        let slot = {
            let mut running = self.running();
            if running.as_ref().is_none_or(|it| it.turn != turn) {
                *running = Some(self.begin(turn));
            }
            running.as_ref().map(|it| it.slot.clone())
        };
        let Some(slot) = slot else { return };
        let mut picture = slot.kept().spare.pop().unwrap_or_default();
        picture.resize(size);
        if picture.size().0 == 0 || picture.size().1 == 0 {
            return;
        }
        fill(picture.canvas());
        let mut kept = slot.kept();
        let missed = kept.picture.replace(picture);
        kept.spare.extend(missed);
        drop(kept);
        slot.came.notify_all();
    }

    fn begin(&self, turn: u64) -> Running {
        let slot = Arc::<Slot>::default();
        let (effects, open, outlet) =
            (self.effects.clone(), self.open.clone(), self.outlet.clone());
        let id = effects.enter();
        let report = Report {
            effects: effects.clone(),
            id,
            over: false,
        };
        let mine = slot.clone();
        let thread = thread::Builder::new().name("camera-background".into());
        // What cannot start drops the report, which says that it failed.
        let _ = thread.spawn(move || {
            let mut report = report;
            let work = Work {
                effects,
                id,
                turn,
                slot: mine,
                outlet,
                looking: Looking::begin(open),
                mixer: Mixer::default(),
            };
            work.run();
            report.over = true;
        });
        Running {
            turn,
            slot,
            effects: self.effects.clone(),
            id,
        }
    }
}

/// Says that an effect failed, should its thread end in any other way than by being told to. Nothing is handed on then
/// until it is tried again.
struct Report {
    effects: Effects,
    id: u64,
    over: bool,
}
impl Drop for Report {
    fn drop(&mut self) {
        if !self.over {
            self.effects.tell(self.id, State::Failed);
        }
    }
}

/// The thread that looks for the person. It has one picture at a time.
struct Looking {
    ask: Sender<Sample>,
    /// First that it is ready, then the masks, each with what it was made from, to be written over.
    answers: Receiver<Result<(Vec<f32>, Sample), String>>,
    spare: Option<Sample>,
}
impl Looking {
    fn begin(open: Arc<Open>) -> Self {
        let ((ask, asked), (answer, answers)) = (channel::<Sample>(), channel());
        let thread = thread::Builder::new().name("camera-person".into());
        // Where it cannot start, both ends of it are gone, which the other thread notices.
        let _ = thread.spawn(move || {
            let mut eye = match open() {
                Ok(eye) => eye,
                Err(why) => return drop(answer.send(Err(why))),
            };
            if answer.send(Ok((vec![], Sample::default()))).is_err() {
                return;
            }
            for sample in asked {
                let mask = eye(&sample);
                if answer.send(Ok((mask, sample))).is_err() {
                    return;
                }
            }
        });
        Self {
            ask,
            answers,
            spare: None,
        }
    }
}

struct Work {
    effects: Effects,
    id: u64,
    turn: u64,
    slot: Arc<Slot>,
    outlet: Arc<Outlet>,
    looking: Looking,
    mixer: Mixer,
}

impl Work {
    fn run(mut self) {
        let began = Instant::now();
        let cores = thread::available_parallelism().map_or(1, usize::from);
        let mut course = Course::new(cores, Duration::ZERO);
        while let Some(picture) = self.slot.next() {
            let came = began.elapsed();
            course.watch(came);
            self.hear(&mut course, began, Duration::ZERO);
            if let Some(picture) = picture {
                if course.look(came) {
                    self.look(&picture, &mut course, began);
                }
                if let Some(show) = course.show(came)
                    && !self.show(&picture, show, &course)
                {
                    return;
                }
                self.slot.kept().spare.push(picture);
            }
            if course.failed() {
                self.effects.tell(self.id, State::Failed);
            }
        }
    }

    fn look(&mut self, picture: &Picture, course: &mut Course, began: Instant) {
        let mut sample = self.looking.spare.take().unwrap_or_default();
        sample.take(picture);
        if self.looking.ask.send(sample).is_err() {
            return course.fail();
        }
        self.hear(course, began, WAIT);
    }

    /// Takes what the other thread answered, if it does so in time.
    fn hear(&mut self, course: &mut Course, began: Instant, wait: Duration) {
        if course.failed() {
            return;
        }
        let answer = if wait.is_zero() {
            match self.looking.answers.try_recv() {
                Err(TryRecvError::Empty) => return,
                answer => answer.map_err(|_| ()),
            }
        } else {
            match self.looking.answers.recv_timeout(wait) {
                Err(RecvTimeoutError::Timeout) => return,
                answer => answer.map_err(|_| ()),
            }
        };
        match answer {
            Ok(Ok((mask, sample))) if mask.is_empty() => {
                self.looking.spare = Some(sample);
                course.ready();
            }
            Ok(Ok((mask, sample))) => {
                self.looking.spare = Some(sample);
                if mask.len() != SEEN.0 * SEEN.1 {
                    course.fail();
                } else if course.answered(began.elapsed()) {
                    self.mixer.mask(&mask);
                }
            }
            Ok(Err(why)) => {
                eprintln!("the background of the camera does not work: {why}");
                course.fail();
            }
            Err(()) => course.fail(),
        }
    }

    /// Hands on what is seen of a picture. Answers whether it goes on.
    fn show(&mut self, picture: &Picture, show: Show, course: &Course) -> bool {
        let chosen = self.effects.chosen().filter(|(_, turn)| *turn == self.turn);
        let (Some((behind, _)), false) = (chosen, self.slot.over()) else {
            return false;
        };
        let size = course.size(picture.size());
        (self.outlet)(size, &mut |canvas| match show {
            Show::Person => self.mixer.draw(picture, &behind, canvas, size),
            Show::Ground => ground(canvas),
        });
        if show == Show::Person {
            let state = if course.rate().pictures < 30 {
                State::Reduced
            } else {
                State::Ready
            };
            self.effects.tell(self.id, state);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mix::Behind;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Counts what is handed on: pictures with nothing but the ground, and others.
    fn stage(
        open: impl Fn() -> Result<Eye, String> + Send + Sync + 'static,
    ) -> (Stage, Arc<[AtomicUsize; 2]>) {
        let effects = Effects::default();
        effects.choose(Some(Behind::Colours([[200; 3]; 3])));
        let counts = Arc::<[AtomicUsize; 2]>::default();
        let count = counts.clone();
        let outlet = move |size, draw: &mut dyn FnMut(Canvas)| {
            let (mut made, mut dark) = (Picture::default(), Picture::default());
            made.resize(size);
            dark.resize(size);
            draw(made.canvas());
            ground(dark.canvas());
            count[usize::from(made != dark)].fetch_add(1, Ordering::Relaxed);
        };
        (
            Stage::with(effects, Arc::new(open), Arc::new(outlet)),
            counts,
        )
    }
    /// Gives white pictures for this long.
    fn give(stage: &Stage, long: u64) {
        for _ in 0..long / 20 {
            stage.put((64, 36), |canvas| {
                for plane in canvas {
                    plane.points.fill(235);
                }
            });
            thread::sleep(Duration::from_millis(20));
        }
    }
    fn counted(counts: &[AtomicUsize; 2]) -> (usize, usize) {
        let [ground, others] = counts;
        (
            ground.load(Ordering::Relaxed),
            others.load(Ordering::Relaxed),
        )
    }

    #[test]
    fn a_network_that_hangs_shows_a_dark_ground() {
        let hang = || {
            Ok(Box::new(|_: &Sample| -> Vec<f32> {
                loop {
                    thread::park()
                }
            }) as Eye)
        };
        let (stage, counts) = stage(hang);
        give(&stage, 400);
        let (ground, others) = counted(&counts);
        assert!(ground > 5 && others == 0, "{ground} and {others}");
        assert_eq!(stage.effects.state(), State::Preparing);
    }

    #[test]
    fn one_that_breaks_is_told_and_can_be_tried_again() {
        let (tries, broken) = (AtomicUsize::new(0), 1);
        let (stage, counts) = stage(move || {
            let try_now = tries.fetch_add(1, Ordering::Relaxed);
            if try_now == broken {
                return Err("not this time".into());
            }
            Ok(Box::new(move |_: &Sample| {
                assert!(try_now > broken, "the first one ends while it looks");
                vec![0_f32; SEEN.0 * SEEN.1]
            }) as Eye)
        });
        for _ in 0..2 {
            give(&stage, 300);
            assert_eq!(stage.effects.state(), State::Failed);
            let before = counted(&counts);
            give(&stage, 200);
            let after = counted(&counts);
            assert!(
                after.0 > before.0 && after.1 == 0,
                "the ground stays, and nothing else comes"
            );
            stage.effects.retry();
        }
        give(&stage, 300);
        assert_eq!(stage.effects.state(), State::Ready);
        assert!(counted(&counts).1 > 5);
    }

    #[test]
    fn a_camera_never_waits() {
        let slow = |_: &Sample| {
            thread::sleep(Duration::from_millis(200));
            vec![0_f32; SEEN.0 * SEEN.1]
        };
        let (stage, _) = stage(move || Ok(Box::new(slow) as Eye));
        let began = Instant::now();
        for _ in 0..100 {
            stage.put((64, 36), |_| {});
        }
        assert!(
            began.elapsed() < Duration::from_millis(100),
            "{:?}",
            began.elapsed()
        );
        // One waits and the others are written over again: they do not pile up.
        let running = stage.running();
        let kept = running.as_ref().unwrap().slot.kept();
        assert!(kept.spare.len() < 4, "{}", kept.spare.len());
    }
}
