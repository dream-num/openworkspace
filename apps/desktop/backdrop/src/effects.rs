//! What a person chose to stand behind them, and how it goes. One of these serves every camera a client opens: the one
//! before a call, the one in it, and the one of a direct call.

use crate::mix::Behind;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nothing is chosen, or no camera is open.
    #[default]
    Off,
    /// The first picture with it is not there yet. A dark ground is seen and sent.
    Preparing,
    Ready,
    /// It is there, with fewer or smaller pictures, since this computer is slow.
    Reduced,
    /// It does not work here. A dark ground is seen and sent until it is tried again or switched off.
    Failed,
}

#[derive(Clone, Default)]
pub struct Effects(Arc<Mutex<Kept>>);

#[derive(Default)]
struct Kept {
    behind: Option<Behind>,
    /// Grows when it is switched on or tried again: everything begins anew then.
    turn: u64,
    state: State,
    /// Which stage says how it goes: the newest, where one camera opens while the other closes.
    stage: u64,
    told: Vec<(u64, Told)>,
    count: u64,
}
type Told = Arc<dyn Fn(State) + Send + Sync>;

/// Hears nothing any more once this is dropped.
pub struct Listening {
    effects: Effects,
    id: u64,
}
impl Drop for Listening {
    fn drop(&mut self) {
        self.effects.kept().told.retain(|(id, _)| *id != self.id);
    }
}

impl Effects {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Another picture behind them takes the place of the one before without a gap.
    pub fn choose(&self, behind: Option<Behind>) {
        let mut kept = self.kept();
        if kept.behind.is_none() && behind.is_some() {
            kept.turn += 1;
        }
        let off = behind.is_none();
        kept.behind = behind;
        drop(kept);
        if off {
            self.tell(None, State::Off);
        }
    }
    /// Tries again after it failed.
    pub fn retry(&self) {
        self.kept().turn += 1;
    }

    pub fn state(&self) -> State {
        self.kept().state
    }
    /// Hears each change, on a thread of the camera's.
    pub fn listen(&self, told: impl Fn(State) + Send + Sync + 'static) -> Listening {
        let mut kept = self.kept();
        kept.count += 1;
        let id = kept.count;
        kept.told.push((id, Arc::new(told)));
        Listening {
            effects: self.clone(),
            id,
        }
    }

    /// What is chosen now, and in which turn.
    pub(crate) fn chosen(&self) -> Option<(Behind, u64)> {
        let kept = self.kept();
        Some((kept.behind.clone()?, kept.turn))
    }
    pub(crate) fn on(&self) -> bool {
        self.kept().behind.is_some()
    }
    /// A new stage says how it goes from now on.
    pub(crate) fn enter(&self) -> u64 {
        let mut kept = self.kept();
        kept.count += 1;
        kept.stage = kept.count;
        kept.stage
    }
    pub(crate) fn tell(&self, stage: Option<u64>, state: State) {
        let told: Vec<_> = {
            let mut kept = self.kept();
            // Nothing is told of an effect that was switched off meanwhile.
            let known = stage.is_none_or(|stage| stage == kept.stage && kept.behind.is_some());
            if !known && state != State::Off || stage.is_some_and(|it| it != kept.stage) {
                return;
            }
            if kept.state == state {
                return;
            }
            kept.state = state;
            kept.told.iter().map(|(_, told)| told.clone()).collect()
        };
        for told in told {
            told(state);
        }
    }
}
