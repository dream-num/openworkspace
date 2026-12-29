//! What a face keeps from one frame to the next, ported from Open Bot Avatar 0.4.0 (`animator.ts`, `mood.ts` and
//! `follow.ts`, MIT): the look that follows the pointer, and the way from one state to the next. A change that comes
//! while another is under way goes on from where that one is.

use super::motion::{Before, Blend, DONE_TURN, Gaze, State, smooth};

/// How long one state takes to become another, in seconds.
const CHANGES: f64 = 0.42;

/// Where the pointer is from a face, from -1 to 1 to the right and down. It counts from the eyes, no stronger along a
/// corner than straight, and hardly more from far away. `eyes` are at a share of the box.
pub(super) fn toward(
    pointer: (f64, f64),
    corner: (f64, f64),
    size: f64,
    eyes: (f64, f64),
) -> (f64, f64) {
    let reach = size.max(160.);
    let x = (pointer.0 - (corner.0 + size * eyes.0)) / reach;
    let y = (pointer.1 - (corner.1 + size * eyes.1)) / reach;
    let far = x.hypot(y);
    if !far.is_finite() || far < 1e-9 {
        return (0., 0.);
    }
    let soft = far.tanh() / far;
    (x * soft, y * soft)
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Look {
    to: (f64, f64),
    /// Zero at rest, one while it follows.
    attention: f64,
}
struct Shown {
    state: State,
    happy: bool,
    blend: Option<Box<Blend>>,
    /// When the change to it began, and when the state did.
    since: f64,
    began: f64,
}
#[derive(Default)]
pub(super) struct Animator {
    look: Look,
    /// The look is on its way still.
    turns: bool,
    last: Option<f64>,
    shown: Option<Shown>,
}
pub(super) struct Now {
    pub gaze: Option<Gaze>,
    pub blend: Option<Box<Blend>>,
    pub age: f64,
}

impl Animator {
    /// The next frame, at `now` seconds of a clock that only goes on. `target` is what [`toward`] says of the pointer.
    pub fn step(
        &mut self,
        now: f64,
        (state, happy): (State, bool),
        target: Option<(f64, f64)>,
        still: bool,
    ) -> Now {
        let passed = self.last.map_or(0., |last| now - last).clamp(0., 0.1);
        self.last = Some(now);
        self.follow(target, passed, still);
        let shown = match self.shown.take() {
            // Who is there with something done has finished celebrating. Every other state begins now.
            None => Shown {
                state,
                happy,
                blend: None,
                since: now,
                began: now - if state == State::Done { DONE_TURN } else { 0. },
            },
            Some(shown) if (shown.state, shown.happy) == (state, happy) => shown,
            Some(shown) => {
                let under_way = shown.blend.map(|blend| {
                    let share = smooth((now - shown.since) / CHANGES);
                    Box::new(Blend { share, ..*blend })
                });
                let before = Before {
                    state: shown.state,
                    happy: shown.happy,
                    age: now - shown.began,
                    blend: under_way,
                };
                let from = settled(before, 1., 0);
                Shown {
                    state,
                    happy,
                    blend: (!still).then(|| Box::new(Blend { from, share: 0. })),
                    since: now,
                    began: if state == shown.state {
                        shown.began
                    } else {
                        now
                    },
                }
            }
        };
        let shown = self.shown.insert(shown);
        let share = smooth((now - shown.since) / CHANGES);
        if still || share >= 1. {
            shown.blend = None;
        }
        let weight = smooth(self.look.attention);
        Now {
            gaze: (weight > 0.).then_some(Gaze {
                to: self.look.to,
                weight,
            }),
            blend: shown.blend.as_ref().map(|blend| {
                let from = blend.from.clone();
                Box::new(Blend { from, share })
            }),
            age: now - shown.began,
        }
    }

    /// Whether it is on its way from one state or one look to another.
    pub fn eases(&self) -> bool {
        self.turns || (self.shown.as_ref()).is_some_and(|shown| shown.blend.is_some())
    }

    /// The look goes to the pointer quickly. Taking it up and losing it are slower, so that nobody starts.
    fn follow(&mut self, target: Option<(f64, f64)>, passed: f64, still: bool) {
        const TRACKS: f64 = 0.12;
        const ATTENDS: f64 = 0.3;
        let goal = target.map_or(Look::default(), |to| Look { to, attention: 1. });
        let ease = |time: f64| {
            if still {
                1.
            } else {
                1. - (-passed / time).exp()
            }
        };
        let tracks = ease(if target.is_some() { TRACKS } else { ATTENDS });
        let look = self.look;
        let next = Look {
            to: (
                look.to.0 + (goal.to.0 - look.to.0) * tracks,
                look.to.1 + (goal.to.1 - look.to.1) * tracks,
            ),
            attention: look.attention + (goal.attention - look.attention) * ease(ATTENDS),
        };
        let left = (goal.to.0 - next.to.0).abs().max(
            (goal.to.1 - next.to.1)
                .abs()
                .max((goal.attention - next.attention).abs()),
        );
        self.turns = left > 0.002;
        self.look = if self.turns { next } else { goal };
    }
}

/// What a new change eases out of. Older changes that hardly show any more are left out, so that many quick ones do
/// not pile up.
fn settled(before: Before, share: f64, depth: usize) -> Before {
    let blend = before.blend.and_then(|blend| {
        let rest = share * (1. - blend.share);
        (rest >= 0.02 && depth < 3).then(|| {
            Box::new(Blend {
                from: settled(blend.from, rest, depth + 1),
                share: blend.share,
            })
        })
    });
    Before { blend, ..before }
}
