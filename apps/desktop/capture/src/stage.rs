//! The devices of one recording, and the recording. What they see and hear goes to the file as it comes, on a thread of
//! its own: nothing of a long recording is kept in memory. A clock says how much is recorded. It stands still during a
//! pause, and both the pictures and the sound go by it.

use crate::{
    film::{self, Plan, RATE},
    picture::{fitted, within},
    sound::Ear,
};
use futures_channel::oneshot;
use ows_calls::engine::{Frame, Track};
use ows_ui::capture::{Held, Later, Made, Picture, Rolling, Scrap, Stage, Tell, Trouble};
use std::{
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel},
    },
    time::{Duration, Instant},
};

/// What the page asks the browser for: no recording is larger.
const MOST: (u32, u32) = (1920, 1080);
/// The sound is written this much later than it is heard, for a device that hands it over late.
const LATE: Duration = Duration::from_millis(120);
/// A picture that stands still is written again this often, so that the file has one near every place.
const AGAIN: Duration = Duration::from_millis(500);
/// The first pictures of a camera are often dark: a film is known by one this far from its beginning.
const POSTER: Duration = Duration::from_secs(1);
/// Two pictures are at least this far from each other: a file has no two at one time.
const APART: Duration = Duration::from_millis(8);
/// How often the thread looks at what waits.
const TURN: Duration = Duration::from_millis(10);

pub fn picture(frame: Frame) -> Picture {
    Picture {
        width: frame.width,
        height: frame.height,
        points: frame.points,
    }
}

/// How much is recorded, without the pauses.
#[derive(Default)]
struct Clock {
    /// Since when it goes, and how much there was before.
    since: Option<Instant>,
    before: Duration,
    /// Whether the file is there. A system takes a moment to make its encoder ready, and until then nothing is recorded.
    begun: bool,
    /// Whether it should go. The person may rest before the file is there.
    on: bool,
}
impl Clock {
    fn far(&self) -> Duration {
        self.before + self.since.map(|since| since.elapsed()).unwrap_or_default()
    }
    fn go(&mut self, on: bool) {
        self.before = self.far();
        self.on = on;
        self.since = (on && self.begun).then(Instant::now);
    }
    /// The file is there.
    fn begin(&mut self) {
        self.begun = true;
        self.go(self.on);
    }
    /// It stops there, and is no further whatever time it was found out.
    fn stop_at(&mut self, at: Duration) {
        (self.since, self.before, self.on) = (None, at, false);
    }
}

struct Shared {
    clock: Mutex<Clock>,
    state: Mutex<Rolling>,
}

/// A recording that runs.
struct Tape {
    shared: Arc<Shared>,
    finish: Sender<oneshot::Sender<Result<Made, Trouble>>>,
    /// Ends the pictures, and with them the thread, when the recording is thrown away.
    _pictures: ows_calls::engine::Watch,
}

pub struct Set {
    pub track: Arc<dyn Track>,
    pub ears: Arc<Vec<Ear>>,
    pub narrated: bool,
    /// A screen, not a camera.
    pub screen: bool,
    pub limit: Duration,
    tape: Mutex<Option<Tape>>,
}

impl Set {
    pub fn new(track: Arc<dyn Track>, screen: bool, limit: Duration) -> Self {
        Self {
            track,
            ears: Arc::default(),
            narrated: false,
            screen,
            limit,
            tape: Mutex::default(),
        }
    }
    fn on_tape<T>(&self, then: impl FnOnce(&Shared) -> T) -> Option<T> {
        self.tape
            .lock()
            .unwrap()
            .as_ref()
            .map(|tape| then(&tape.shared))
    }
}
impl Drop for Set {
    fn drop(&mut self) {
        self.track.stop();
    }
}

impl Stage for Set {
    fn narrated(&self) -> bool {
        self.narrated
    }

    fn watch(&self, width: u32, sink: Tell<Picture>) -> Held {
        let watch = self
            .track
            .watch(Box::new(move |frame| sink(picture(frame))));
        watch.fit(width);
        // It is only ever dropped, by one thread.
        Box::new(Mutex::new(watch))
    }

    fn begin(&self) -> Result<(), Trouble> {
        let file = Scrap::new("mp4").map_err(|error| Trouble::Other(error.to_string()))?;
        let shared = Arc::new(Shared {
            clock: Mutex::default(),
            state: Mutex::new(Rolling::On),
        });
        // One picture waits at most. The next one is a moment away.
        let (show, shown) = sync_channel(1);
        let watch = self.track.watch(show_to(show));
        watch.fit(MOST.0);
        let (finish, finished) = channel();
        let roll = Roll {
            shared: shared.clone(),
            ears: self.ears.clone(),
            screen: self.screen,
            limit: self.limit,
            file: Arc::new(file),
            shown,
            finished,
        };
        self.ears.iter().for_each(Ear::forget);
        shared.clock.lock().unwrap().go(true);
        let thread = std::thread::Builder::new().name("capture-film".into());
        let spawned = thread.spawn(move || roll.run());
        spawned.map_err(|error| Trouble::Other(error.to_string()))?;
        *self.tape.lock().unwrap() = Some(Tape {
            shared,
            finish,
            _pictures: watch,
        });
        Ok(())
    }

    fn pause(&self, paused: bool) {
        self.on_tape(|tape| {
            let mut clock = tape.clock.lock().unwrap();
            if clock.on == paused && *tape.state.lock().unwrap() == Rolling::On {
                clock.go(!paused);
            }
        });
    }

    fn far(&self) -> Duration {
        let far = self.on_tape(|tape| tape.clock.lock().unwrap().far());
        far.unwrap_or_default().min(self.limit)
    }

    fn state(&self) -> Rolling {
        let state = self.on_tape(|tape| tape.state.lock().unwrap().clone());
        match state {
            Some(state) if state != Rolling::On => state,
            _ if self.track.ended() => Rolling::Gone,
            _ => Rolling::On,
        }
    }

    fn finish(&self) -> Later<Made> {
        let (answer, answered) = oneshot::channel();
        // Without a recording, or where its thread is gone, nobody answers.
        if let Some(tape) = self.tape.lock().unwrap().as_ref() {
            tape.shared.clock.lock().unwrap().go(false);
            let _ = tape.finish.send(answer);
        }
        answered
    }
}
fn show_to(to: SyncSender<Picture>) -> Tell<Frame> {
    Box::new(move |frame| drop(to.try_send(picture(frame))))
}

/// The thread that writes.
struct Roll {
    shared: Arc<Shared>,
    ears: Arc<Vec<Ear>>,
    screen: bool,
    limit: Duration,
    file: Arc<Scrap>,
    shown: Receiver<Picture>,
    finished: Receiver<oneshot::Sender<Result<Made, Trouble>>>,
}

/// The film, once the first picture said how large it is.
struct Film {
    out: Box<dyn film::Write>,
    size: (u32, u32),
    /// The last picture and when it was written, and one that came too soon after it.
    last: Picture,
    at: Duration,
    next: Option<Picture>,
    /// The one the film is known by.
    poster: Picture,
    /// How many values of sound are written.
    heard: u64,
}
impl Film {
    fn show(&mut self, picture: Option<Picture>, at: Duration) -> Result<(), String> {
        self.next = picture.or(self.next.take());
        let due = if self.next.is_some() { APART } else { AGAIN };
        if at < self.at + due {
            return Ok(());
        }
        self.put(at)
    }
    fn put(&mut self, at: Duration) -> Result<(), String> {
        if let Some(picture) = self.next.take() {
            self.last = fitted(&picture, self.size);
        }
        if self.at < POSTER {
            self.poster = self.last.clone();
        }
        self.at = at;
        self.out.picture(&self.last, at)
    }
    /// Writes what was heard up to `to`: all of it at once, and silence where nobody said anything.
    fn hear(&mut self, ears: &[Ear], to: Duration) -> Result<(), String> {
        if ears.is_empty() {
            return Ok(());
        }
        let due = (to.as_secs_f64() * f64::from(RATE)) as u64;
        let count = due.saturating_sub(self.heard) as usize;
        let mut all = vec![0_i16; count];
        for ear in ears {
            for (sum, value) in all.iter_mut().zip(ear.take(count)) {
                *sum = sum.saturating_add(value);
            }
        }
        self.heard += count as u64;
        self.out.sound(&all)
    }
}

impl Roll {
    fn run(self) {
        match self.film() {
            // Whoever wanted it was told, or threw it away.
            Ok(()) => {}
            Err(why) => {
                eprintln!("a recording failed: {why}");
                self.shared.clock.lock().unwrap().go(false);
                *self.shared.state.lock().unwrap() = Rolling::Failed(why.clone());
                if let Ok(answer) = self.finished.recv() {
                    let _ = answer.send(Err(Trouble::Other(why)));
                }
            }
        }
    }

    fn film(&self) -> Result<(), String> {
        let mut film: Option<Film> = None;
        let mut paused = false;
        loop {
            let picture = match self.shown.recv_timeout(TURN) {
                Ok(picture) => Some(picture),
                Err(RecvTimeoutError::Timeout) => None,
                // Whatever showed them is gone, or whoever recorded threw it away.
                Err(RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(TURN);
                    None
                }
            };
            let (at, goes) = {
                let mut clock = self.shared.clock.lock().unwrap();
                if clock.since.is_some() && clock.far() >= self.limit {
                    clock.stop_at(self.limit);
                    *self.shared.state.lock().unwrap() = Rolling::Limit;
                }
                (clock.far(), clock.since.is_some())
            };
            match (&mut film, picture) {
                (None, None) => {}
                (None, Some(picture)) => {
                    film = Some(self.begin(picture)?);
                    self.ears.iter().for_each(Ear::forget);
                    self.shared.clock.lock().unwrap().begin();
                }
                (Some(film), picture) if goes => {
                    if std::mem::take(&mut paused) {
                        // What was said during the pause is nobody's business.
                        self.ears.iter().for_each(Ear::forget);
                    }
                    film.show(picture, at)?;
                    film.hear(&self.ears, at.saturating_sub(LATE))?;
                }
                (Some(film), _) if !std::mem::replace(&mut paused, true) => {
                    // What was said last is still on its way out of the device.
                    std::thread::sleep(LATE);
                    film.hear(&self.ears, at)?;
                }
                _ => {}
            }
            match self.finished.try_recv() {
                Ok(answer) => {
                    let film = film.take().ok_or("nothing was seen")?;
                    let _ = answer.send(self.end(film, at).map_err(Trouble::Other));
                    return Ok(());
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return Ok(()),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    /// The recording begins with its first picture, however long that took to come.
    fn begin(&self, picture: Picture) -> Result<Film, String> {
        let size = within((picture.width, picture.height), MOST);
        let plan = Plan {
            size,
            bits: if self.screen {
                film::SCREEN
            } else {
                film::CAMERA
            },
            screen: self.screen,
            sound: !self.ears.is_empty(),
        };
        let mut film = Film {
            out: film::write(self.file.path(), plan).map_err(|trouble| format!("{trouble:?}"))?,
            size,
            last: picture.clone(),
            poster: picture.clone(),
            at: Duration::ZERO,
            next: Some(picture),
            heard: 0,
        };
        film.put(Duration::ZERO)?;
        Ok(film)
    }

    fn end(&self, film: Film, at: Duration) -> Result<Made, String> {
        // No film is shorter than a moment, or no program shows it.
        let at = at.max(film.at + Duration::from_millis(33));
        film.out.finish(at)?;
        Ok(Made {
            file: self.file.clone(),
            length: at,
            size: film.size,
            poster: film.poster,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Notes when each picture was written, and its first value.
    struct Notes(Arc<Mutex<Vec<(Duration, u8)>>>);
    impl film::Write for Notes {
        fn picture(&mut self, picture: &Picture, at: Duration) -> Result<(), String> {
            self.0.lock().unwrap().push((at, picture.points[0]));
            Ok(())
        }
        fn sound(&mut self, _: &[i16]) -> Result<(), String> {
            Ok(())
        }
        fn finish(self: Box<Self>, _: Duration) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn no_two_pictures_have_one_time_and_none_is_lost() {
        let notes = Arc::<Mutex<Vec<_>>>::default();
        let shade = |shade: u8| Picture::new(2, 2, vec![shade; 16]);
        let mut film = Film {
            out: Box::new(Notes(notes.clone())),
            size: (2, 2),
            last: shade(1),
            poster: shade(1),
            at: Duration::ZERO,
            next: Some(shade(1)),
            heard: 0,
        };
        let ms = Duration::from_millis;
        film.put(ms(0)).unwrap();
        // The second is there as soon as the first is written. It waits until it is due.
        film.show(Some(shade(2)), Duration::from_nanos(300))
            .unwrap();
        film.show(None, ms(3)).unwrap();
        film.show(None, ms(10)).unwrap();
        // Of two that come at once the newer one counts, and what stands still is written again after a while.
        film.show(Some(shade(3)), ms(11)).unwrap();
        film.show(Some(shade(4)), ms(20)).unwrap();
        film.show(None, ms(400)).unwrap();
        film.show(None, ms(530)).unwrap();
        let written = [(0, 1), (10, 2), (20, 4), (530, 4)];
        assert_eq!(*notes.lock().unwrap(), written.map(|(at, it)| (ms(at), it)));
    }
}
