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
impl State {
    /// The person is seen before what they chose, as well as this computer can show it.
    pub fn works(self) -> bool {
        matches!(self, Self::Ready | Self::Reduced)
    }
}

#[derive(Clone, Default)]
pub struct Effects(Arc<Mutex<Kept>>);

#[derive(Default)]
struct Kept {
    behind: Option<Behind>,
    /// Grows when it is switched on or tried again: everything begins anew then.
    turn: u64,
    /// How it goes with each camera that is open, the newest last. That one counts: one may open while another closes.
    stages: Vec<(u64, State)>,
    /// What was told last.
    state: State,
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
        self.change(|kept| {
            if kept.behind.is_none() && behind.is_some() {
                kept.turn += 1;
            }
            kept.behind = behind;
        });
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
    /// Another stage begins, and says by this number how it goes.
    pub(crate) fn enter(&self) -> u64 {
        self.change(|kept| {
            kept.count += 1;
            kept.stages.push((kept.count, State::Preparing));
            kept.count
        })
    }
    pub(crate) fn tell(&self, stage: u64, state: State) {
        self.change(|kept| {
            for (_, was) in kept.stages.iter_mut().filter(|(id, _)| *id == stage) {
                *was = state;
            }
        });
    }
    pub(crate) fn leave(&self, stage: u64) {
        self.change(|kept| kept.stages.retain(|(id, _)| *id != stage));
    }

    /// Changes something, and tells whoever listens if that changed how it goes.
    fn change<T>(&self, change: impl FnOnce(&mut Kept) -> T) -> T {
        let mut kept = self.kept();
        let answer = change(&mut kept);
        let newest = kept.stages.last().map(|(_, state)| *state);
        let state = newest.filter(|_| kept.behind.is_some()).unwrap_or_default();
        let told: Vec<_> = if std::mem::replace(&mut kept.state, state) == state {
            vec![]
        } else {
            kept.told.iter().map(|(_, told)| told.clone()).collect()
        };
        // Whoever is told may ask something here.
        drop(kept);
        for told in told {
            told(state);
        }
        answer
    }
}
