//! Playing a film. One thread reads its pictures and its sound a little ahead, gives the sound to the speaker, and shows
//! each picture when the speaker is as far: a person notices a sound that jumps, and hardly a picture that waits. A film
//! without sound goes by the clock.

use crate::{
    film::{About, RATE, Read},
    sound::Speaker,
};
use ows_ui::capture::{Film, Picture, Tell, Trouble};
use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// How much sound waits for the speaker, in seconds.
const AHEAD: f64 = 0.4;
/// How many pictures wait to be shown. Each of them is large.
const PICTURES: usize = 3;
/// How often the thread looks whether the next picture is due.
const TURN: Duration = Duration::from_millis(8);

/// Opens a speaker.
pub type Speak = Box<dyn Fn() -> Result<Speaker, Trouble> + Send>;

#[derive(Default)]
struct State {
    plays: bool,
    over: bool,
    at: Duration,
    /// A place the person chose, which nobody went to yet.
    wanted: Option<Duration>,
    closed: bool,
}
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}
impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }
    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state());
        self.changed.notify_all();
    }
}

pub struct Player {
    shared: Arc<Shared>,
    about: About,
}
impl Player {
    pub fn new(film: Box<dyn Read>, speak: Speak, sink: Tell<Picture>) -> Result<Self, Trouble> {
        let about = film.about();
        let shared = Arc::new(Shared {
            // The first picture is shown at once.
            state: Mutex::new(State {
                wanted: Some(Duration::ZERO),
                ..State::default()
            }),
            changed: Condvar::new(),
        });
        let playing = Playing {
            shared: shared.clone(),
            film,
            about,
            speak,
            sink,
            speaker: None,
            waits: VecDeque::new(),
            from: Duration::ZERO,
            since: None,
            pictures_end: false,
            sound_ends: false,
            begins: true,
        };
        let thread = std::thread::Builder::new().name("capture-player".into());
        let spawned = thread.spawn(move || playing.run());
        spawned.map_err(|error| Trouble::Other(error.to_string()))?;
        Ok(Self { shared, about })
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.shared.change(|state| state.closed = true);
    }
}
impl Film for Player {
    fn length(&self) -> Duration {
        self.about.length
    }
    fn size(&self) -> (u32, u32) {
        self.about.size
    }
    fn at(&self) -> Duration {
        let state = self.shared.state();
        state.wanted.unwrap_or(state.at).min(self.about.length)
    }
    fn plays(&self) -> bool {
        self.shared.state().plays
    }
    fn play(&self) {
        self.shared.change(|state| {
            if std::mem::take(&mut state.over) {
                state.wanted = Some(Duration::ZERO);
            }
            state.plays = true;
        });
    }
    fn pause(&self) {
        self.shared.change(|state| state.plays = false);
    }
    fn seek(&self, to: Duration) {
        self.shared.change(|state| {
            (state.wanted, state.over) = (Some(to.min(self.about.length)), false);
        });
    }
}

/// What the thread has.
struct Playing {
    shared: Arc<Shared>,
    film: Box<dyn Read>,
    about: About,
    speak: Speak,
    sink: Tell<Picture>,
    /// Open while it plays.
    speaker: Option<Speaker>,
    /// Pictures that are read and not due.
    waits: VecDeque<(Duration, Picture)>,
    /// Where it plays from, and since when.
    from: Duration,
    since: Option<Instant>,
    pictures_end: bool,
    sound_ends: bool,
    /// No sound was read since the place was chosen.
    begins: bool,
}

impl Playing {
    fn run(mut self) {
        loop {
            let (plays, wanted) = {
                let mut state = self.shared.state();
                while !state.closed
                    && !state.plays
                    && state.wanted.is_none()
                    && self.since.is_none()
                {
                    state = self.shared.changed.wait(state).unwrap();
                }
                if state.closed {
                    return;
                }
                (state.plays, state.wanted)
            };
            let went = match wanted {
                Some(to) => self.go(to),
                None if plays => self.play(),
                None => self.stand(),
            };
            if let Err(why) = went {
                eprintln!("a film ended: {why}");
                self.end();
            }
        }
    }

    /// Goes to a place and shows what is seen there. If it plays, it plays on from there.
    fn go(&mut self, to: Duration) -> Result<(), String> {
        (self.speaker, self.since) = (None, None);
        self.waits.clear();
        (self.pictures_end, self.sound_ends) = (false, !self.about.sound);
        // At the very end nothing is seen any more: the last picture is a moment before.
        let shown = to.min(self.about.length.saturating_sub(Duration::from_millis(50)));
        self.film.seek(shown)?;
        if let Some((_, picture)) = self.film.picture()? {
            (self.sink)(picture);
        }
        (self.from, self.begins) = (to, true);
        let mut state = self.shared.state();
        state.at = to;
        // Somebody may have chosen another place meanwhile.
        if state.wanted == Some(to) {
            state.wanted = None;
        }
        Ok(())
    }

    /// It was stopped: the place is kept, and the speaker is given back.
    fn stand(&mut self) -> Result<(), String> {
        let at = self.at();
        // What was read ahead is read again.
        self.go(at)
    }

    /// How far it is, by what was heard or by the clock.
    fn at(&self) -> Duration {
        let Some(since) = self.since else {
            return self.from;
        };
        let heard = self.speaker.as_ref().filter(|_| !self.sound_ends);
        let heard = heard.and_then(Speaker::heard).map(Duration::from_secs_f64);
        self.from + heard.unwrap_or_else(|| since.elapsed())
    }

    fn play(&mut self) -> Result<(), String> {
        if self.since.is_none() {
            // Without a speaker it is seen and not heard.
            self.speaker = (self.about.sound).then(|| (self.speak)().ok()).flatten();
            self.sound_ends |= self.speaker.is_none();
            self.since = Some(Instant::now());
        }
        if let Some(speaker) = &mut self.speaker {
            while !self.sound_ends && speaker.waits() < AHEAD {
                match self.film.sound()? {
                    Some((at, mut values)) => {
                        if std::mem::take(&mut self.begins) {
                            // What the film has first may begin a little before the place, or after it.
                            let count =
                                |time: Duration| (time.as_secs_f64() * f64::from(RATE)) as usize;
                            let early = count(self.from.saturating_sub(at)).min(values.len());
                            values.drain(..early);
                            let late = count(at.saturating_sub(self.from)).min(RATE as usize * 60);
                            values.splice(..0, std::iter::repeat_n([0; 2], late));
                        }
                        speaker.say(&values);
                    }
                    None => {
                        // The clock goes on from where the sound is.
                        let heard = speaker.heard().unwrap_or_default();
                        let since = Instant::now().checked_sub(Duration::from_secs_f64(heard));
                        (self.sound_ends, self.since) = (true, since.or(self.since));
                    }
                }
            }
        }
        while !self.pictures_end && self.waits.len() < PICTURES {
            match self.film.picture()? {
                Some(next) => self.waits.push_back(next),
                None => self.pictures_end = true,
            }
        }
        let at = self.at();
        let mut due = None;
        while self.waits.front().is_some_and(|(from, _)| *from <= at) {
            due = self.waits.pop_front();
        }
        if let Some((_, picture)) = due {
            (self.sink)(picture);
        }
        if self.waits.is_empty() && self.pictures_end && at >= self.about.length {
            self.end();
            return Ok(());
        }
        let mut state = self.shared.state();
        state.at = at.min(self.about.length);
        if !state.closed && state.plays && state.wanted.is_none() {
            let _ = self.shared.changed.wait_timeout(state, TURN).unwrap();
        }
        Ok(())
    }

    fn end(&mut self) {
        (self.speaker, self.since) = (None, None);
        self.waits.clear();
        self.from = self.about.length;
        let mut state = self.shared.state();
        (state.plays, state.over, state.at) = (false, true, self.about.length);
        state.wanted = None;
    }
}
