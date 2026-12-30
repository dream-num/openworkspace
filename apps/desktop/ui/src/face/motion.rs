//! How an agent's face holds itself at a moment, ported from Open Bot Avatar 0.4.0 (`motion.ts`, MIT, see
//! `docs/licenses.md`), which the page draws it with. A pose follows from the shape's seed and the time alone, so the
//! same moment looks the same in both clients. The numbers are the package's: they change with it or not at all.

use std::f64::consts::{PI, TAU};

/// What an agent does, as its face shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    Thinking,
    Working,
    Waiting,
    Blocked,
    Done,
}
impl State {
    /// By the name that the workspace has for it. Whatever it does not know rests.
    pub fn of(name: &str) -> Self {
        match name {
            "thinking" => Self::Thinking,
            "working" => Self::Working,
            "waiting" => Self::Waiting,
            "blocked" => Self::Blocked,
            "done" => Self::Done,
            _ => Self::Idle,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Thinking => "thinking",
            Self::Working => "working",
            Self::Waiting => "waiting",
            Self::Blocked => "blocked",
            Self::Done => "done",
        }
    }
}

/// How the eyes are drawn: a pill at zero, the happy arc or the slit of someone who waits at one, and anything between.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Eyes {
    pub arc: f64,
    pub slit: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pose {
    /// How far the body is turned to the side and tipped, in radians, and leaned in the picture, in degrees.
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    /// How far it is down (up, below zero), and how it is stretched from its foot.
    pub lift: f64,
    pub wide: f64,
    pub high: f64,
    /// Where the eyes look, from -1 to 1 to the right and down.
    pub gaze: (f64, f64),
    pub blink: f64,
    pub squint: [f64; 2],
    pub eyes: Eyes,
    /// How far the ribbons are out, whether they are a cage of three hoops and not one, and how far they went round.
    pub ribbons: f64,
    pub cage: f64,
    pub sweep: f64,
    /// How far the body has given way to the exclamation mark and to the three dots.
    pub bang: f64,
    pub dots: f64,
}

const YAW: f64 = -0.3;
const PITCH: f64 = 0.2;
const LOOK_YAW: f64 = 0.32;
const LOOK_PITCH: f64 = 0.18;
const LOOK_EYES: f64 = 0.7;

/// A number from 0 to 1 that seed and place lead to.
pub(super) fn noise(seed: u32, at: i64) -> f64 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "it wraps, as in the package"
    )]
    let mut hash = seed ^ (at as i32).cast_unsigned().wrapping_mul(0x9e37_79b1);
    hash = (hash ^ (hash >> 16)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    f64::from(hash ^ (hash >> 16)) / 4_294_967_296.
}
pub(super) fn smooth(share: f64) -> f64 {
    let share = share.clamp(0., 1.);
    share * share * (3. - 2. * share)
}
pub(super) fn mix(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}
/// How many whole rounds of `length` are over by then.
#[expect(
    clippy::cast_possible_truncation,
    reason = "far less than a century of seconds"
)]
fn round(time: f64, length: f64) -> i64 {
    (time / length).floor() as i64
}
#[expect(clippy::cast_precision_loss, reason = "a count of rounds is small")]
fn begins(round: i64, length: f64) -> f64 {
    round as f64 * length
}

/// How long a blink lasts, and a glance from one place to the next.
const BLINKS: f64 = 0.19;
const GLANCES: f64 = 0.16;
const WANDERS: f64 = 1.9;
/// When the lids close around this time: about every four seconds, and now and then twice.
fn lids(seed: u32, time: f64) -> impl Iterator<Item = f64> {
    const SLOT: f64 = 4.2;
    let slot = round(time, SLOT);
    (slot - 1..=slot + 1).flat_map(move |slot| {
        let start = begins(slot, SLOT) + 0.5 + noise(seed, slot * 2) * 2.9;
        let twice = noise(seed, slot * 2 + 1) > 0.8;
        [Some(start), twice.then_some(start + 0.34)]
            .into_iter()
            .flatten()
    })
}
/// How far they are closed.
fn blink(seed: u32, time: f64) -> f64 {
    let shares = lids(seed, time).map(|start| (time - start) / BLINKS);
    let under_way = shares.filter(|share| *share > 0. && *share < 1.);
    under_way.fold(0., |closed, share| closed.max((PI * share).sin()))
}
/// How long someone at rest keeps their eyes as they are. Nothing while they move.
pub(super) fn calm(seed: u32, now: &Moment) -> f64 {
    let time = now.time + noise(seed, 7) * 10.;
    let left = |start: f64, lasts: f64| match start - time {
        until if until > 0. => until,
        until if until > -lasts => 0.,
        _ => f64::INFINITY,
    };
    let blink = lids(seed, time).map(|start| left(start, BLINKS));
    let at = round(time, WANDERS);
    let glance = [at, at + 1].map(|at| left(begins(at, WANDERS), GLANCES));
    blink.chain(glance).fold(f64::INFINITY, f64::min)
}
/// Looks from one place to the next, `lasts` for the way there.
fn glance(time: f64, slot: f64, lasts: f64, place: impl Fn(i64) -> (f64, f64)) -> (f64, f64) {
    let at = round(time, slot);
    let (from, to) = (place(at - 1), place(at));
    let share = smooth((time - begins(at, slot)) / lasts);
    (mix(from.0, to.0, share), mix(from.1, to.1, share))
}
/// The eyes of someone at rest wander, and are in the middle more often than not.
fn wander(seed: u32, time: f64) -> (f64, f64) {
    glance(time, WANDERS, GLANCES, |at| {
        if noise(seed, 1000 + at * 3) < 0.4 {
            return (0., 0.);
        }
        let one = |more, far| (noise(seed, more + at * 3) * 2. - 1.) * far;
        (one(1001, 0.6), one(1002, 0.35))
    })
}
/// At work they dart from one thing to the next, mostly down.
fn dart(seed: u32, time: f64) -> (f64, f64) {
    glance(time, 0.62, 0.12, |at| {
        let across = (noise(seed, 2001 + at * 3) * 2. - 1.) * 0.8;
        (across, 0.1 + noise(seed, 2002 + at * 3) * 0.5)
    })
}

/// How long the celebration of something done lasts, with the ribbons' way back.
pub(super) const DONE_TURN: f64 = 3.87;
/// From one celebration to the next.
const DONE_AGAIN: f64 = 6.2;
const DONE_SWEEPS: f64 = 9.;
const DONE_DRAWS_IN: f64 = 0.5;

const WORK_TURN: f64 = 1.5;
/// How far into a turn somebody at work is, who throws themself into it every few seconds.
fn work_turn(seed: u32, age: f64) -> Option<f64> {
    const AGAIN: f64 = 7.5;
    let first = 1.2 + 1.2 * noise(seed, 41);
    if age < first {
        return None;
    }
    let turn = round(age - first, AGAIN);
    // One may begin late, so that the one before it runs still.
    [turn, turn - 1].into_iter().find_map(|turn| {
        let late = match turn {
            ..0 => return None,
            0 => 0.,
            _ => 1.5 * noise(seed, 60 + turn),
        };
        let into = age - (first + begins(turn, AGAIN) + late);
        (0. ..WORK_TURN).contains(&into).then_some(into)
    })
}

/// How far the ribbons of a celebration have gone round: a swing back, then ever faster, then slower to the end.
fn celebration(time: f64) -> f64 {
    const SPEED: f64 = (DONE_SWEEPS * TAU + 0.5) / 2.4625;
    match time {
        ..=0. => 0.,
        ..0.24 => -0.25 * (1. - (PI * time / 0.24).cos()),
        ..0.54 => -0.5 + SPEED * (time - 0.24).powi(2) / 0.6,
        ..2.54 => -0.5 + SPEED * (time - 0.39),
        ..3.79 => {
            let left = 1. - (time - 2.54) / 1.25;
            -0.5 + SPEED * 2.15 + 1.25 * SPEED * (1. - left.powi(4)) / 4.
        }
        _ => DONE_SWEEPS * TAU,
    }
}

/// What is looked at, and how much of the look is there already.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Gaze {
    pub to: (f64, f64),
    pub weight: f64,
}
/// What the face showed before, which it eases out of.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Before {
    pub state: State,
    pub happy: bool,
    pub age: f64,
    pub blend: Option<Box<Blend>>,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Blend {
    pub from: Before,
    pub share: f64,
}
/// A moment of a face.
#[derive(Clone, Debug)]
pub(super) struct Moment {
    pub time: f64,
    pub state: State,
    pub happy: bool,
    /// Seconds since the state began.
    pub age: f64,
    pub gaze: Option<Gaze>,
    /// It holds still, with the state's look.
    pub still: bool,
    pub blend: Option<Box<Blend>>,
}

pub(super) fn pose(seed: u32, now: &Moment) -> Pose {
    let pose = alone(seed, now);
    let Some(blend) = now.blend.as_ref().filter(|blend| blend.share < 1.) else {
        return pose;
    };
    let from = &blend.from;
    // A change of mood alone leaves the state's clock running. A state that was left stays at the age that it had.
    let age = if from.state == now.state {
        now.age
    } else {
        from.age
    };
    let before = Moment {
        state: from.state,
        happy: from.happy,
        age,
        blend: from.blend.clone(),
        ..*now
    };
    between(self::pose(seed, &before), pose, blend.share)
}

/// Part of the way from one pose to another, the eyes' shape and the marks included.
fn between(a: Pose, b: Pose, share: f64) -> Pose {
    let share = share.clamp(0., 1.);
    let mix = |from, to| mix(from, to, share);
    // Ribbons stay where the side that shows them brought them: they would run back while they fade.
    let kept = |from, to| match (a.ribbons > 0., b.ribbons > 0.) {
        (true, true) => mix(from, to),
        (true, false) => from,
        (false, _) => to,
    };
    Pose {
        yaw: mix(a.yaw, b.yaw),
        pitch: mix(a.pitch, b.pitch),
        roll: mix(a.roll, b.roll),
        lift: mix(a.lift, b.lift),
        wide: mix(a.wide, b.wide),
        high: mix(a.high, b.high),
        gaze: (mix(a.gaze.0, b.gaze.0), mix(a.gaze.1, b.gaze.1)),
        blink: mix(a.blink, b.blink),
        squint: std::array::from_fn(|eye| mix(a.squint[eye], b.squint[eye])),
        eyes: Eyes {
            arc: mix(a.eyes.arc, b.eyes.arc),
            slit: mix(a.eyes.slit, b.eyes.slit),
        },
        ribbons: mix(a.ribbons, b.ribbons),
        cage: kept(a.cage, b.cage),
        sweep: kept(a.sweep, b.sweep),
        bang: mix(a.bang, b.bang),
        dots: mix(a.dots, b.dots),
    }
}

/// The pose of a state by itself.
#[expect(
    clippy::too_many_lines,
    reason = "one state after the other, as in the package"
)]
fn alone(seed: u32, now: &Moment) -> Pose {
    let still = now.still;
    let live = if still { 0. } else { 1. };
    // Each shape is at another place of its round, so that several of them do not move in step.
    let time = live * (now.time + noise(seed, 7) * 10.);
    let wave = |length: f64, begin: f64| live * (TAU * time / length + begin).sin();
    let weight = now.gaze.map_or(0., |gaze| gaze.weight.clamp(0., 1.));
    // Who looks at something holds their aim.
    let sway = 1. - 0.7 * weight;
    let mut pose = Pose {
        yaw: YAW,
        pitch: PITCH,
        wide: 1.,
        high: 1.,
        eyes: Eyes {
            arc: if now.happy { 1. } else { 0. },
            slit: 0.,
        },
        ..Pose::default()
    };
    // Breathes, sways, blinks and looks around.
    let rest = |pose: &mut Pose, pace: f64| {
        pose.yaw += 0.07 * sway * wave(6.1 * pace, 0.);
        pose.pitch += 0.04 * sway * wave(4.7 * pace, 1.);
        pose.roll = 1.6 * wave(5.3 * pace, 2.);
        pose.lift = -0.45 * live * (1. - (TAU * time / (3.4 * pace)).cos());
        let breath = wave(3.4 * pace, -PI / 2.);
        pose.high = 1. + 0.012 * breath;
        pose.wide = 1. - 0.008 * breath;
        if !still {
            pose.blink = blink(seed, time);
            pose.gaze = wander(seed, time);
        }
    };
    match now.state {
        // Who is happy and has nothing to do hops.
        State::Idle if now.happy => {
            const HOP: f64 = 0.92;
            let share = if still {
                0.5
            } else {
                time.rem_euclid(HOP) / HOP
            };
            let air = 4. * share * (1. - share);
            let land = live * (1. - share.min(1. - share) / 0.12).clamp(0., 1.);
            pose.lift = -3.2 * air * live;
            pose.high = 1. - 0.09 * land + 0.03 * air * live;
            pose.wide = 1. + 0.07 * land - 0.015 * air * live;
            pose.roll = 4.5 * wave(HOP * 2., 0.);
            pose.yaw += 0.1 * wave(HOP * 2., 0.6);
        }
        State::Idle => rest(&mut pose, 1.),
        // Looks up and away, and gives way to the three dots.
        State::Thinking => {
            pose.yaw += 0.12 + 0.05 * sway * wave(7.3, 0.);
            pose.pitch += 0.08;
            pose.roll = -5. + 1.4 * wave(4.1, 0.);
            pose.lift = -0.5 * (1. - (TAU * time / 5.2).cos()) * live;
            pose.gaze = (0.55 + 0.3 * wave(5.6, 0.), -0.8);
            pose.squint = [0.22, 0.32 + 0.1 * wave(3.1, 0.)];
            if !still {
                pose.blink = blink(seed, time * 0.7);
            }
            pose.dots = 1.;
        }
        // Bent over the work, with quick eyes, and every so often a turn with ribbons.
        State::Working => {
            let beat = wave(0.7, 0.);
            pose.yaw += 0.08 * sway * wave(2.3, 0.4);
            pose.pitch -= 0.05;
            pose.roll = 3. + 0.6 * beat;
            pose.lift = -0.3 * (0.5 + 0.5 * beat) * live;
            pose.high = 0.99 - 0.008 * beat;
            pose.wide = 1.005 + 0.005 * beat;
            pose.squint = [0.25, 0.25];
            if still {
                pose.gaze = (0.15, 0.3);
            } else {
                pose.gaze = dart(seed, time);
                pose.blink = blink(seed, time * 1.3);
            }
            let turn = work_turn(seed, now.age.max(0.)).filter(|_| !still);
            if let Some(into) = turn {
                // Once around, eased in like a spring that settles. The eyes follow the band across.
                let eased = 6.2 * into;
                let turn = TAU * (1. - (1. + eased) * (-eased).exp());
                let swell = (turn / 2.).sin();
                pose.ribbons =
                    (into / 0.16).clamp(0., 1.) * ((WORK_TURN - into) / 0.5).clamp(0., 1.);
                pose.sweep = turn;
                pose.yaw += 0.22 * swell;
                pose.roll += 3. * swell;
                pose.lift -= 1.2 * swell;
                let across = pose.gaze.0 * (1. - swell) - 0.85 * turn.sin();
                pose.gaze.0 = across.clamp(-1., 1.);
                pose.gaze.1 = pose.gaze.1 * (1. - swell) - 0.3 * swell;
            }
        }
        // Leans to one side with flat eyes, and sighs now and then.
        State::Waiting => {
            let share = live * time.rem_euclid(6.5) / 6.5;
            let sigh = (TAU * (share / 0.33).clamp(0., 1.)).sin();
            pose.yaw += 0.04 * sway * wave(7.4, 0.);
            pose.pitch += 0.02 + 0.03 * sigh;
            pose.roll = 7. + 1.2 * wave(6.4, 2.);
            pose.lift = -0.3 * (1. - (TAU * time / 6.5).cos()) * live;
            pose.high = 1. + 0.025 * sigh;
            pose.wide = 1. - 0.012 * sigh;
            pose.gaze = (0.5 + 0.15 * wave(8.2, 0.), 0.1);
            pose.eyes.slit = 1. - pose.eyes.arc;
            if !still {
                pose.blink = blink(seed, time * 0.6);
            }
        }
        // Stops, and gives way to the exclamation mark.
        State::Blocked => {
            pose.high = 1.02;
            pose.wide = 0.99;
            pose.bang = 1.;
        }
        // Celebrates, rests, and after a while again, the other way round.
        State::Done => {
            rest(&mut pose, 1.25);
            let age = if still { DONE_TURN } else { now.age.max(0.) };
            let length = DONE_AGAIN * (1. + 0.15 * noise(seed, 31));
            let cycle = round(age, length);
            let since = age - begins(cycle, length);
            if since < DONE_TURN {
                let swell = (PI * since / DONE_TURN).sin();
                let way = if cycle % 2 == 0 { 1. } else { -1. };
                let turned = celebration(since) * way / 3.;
                // The nearest way round to it, so that nothing unwinds whole turns.
                pose.yaw += turned - TAU * (turned / TAU + 0.5).floor();
                pose.lift -= 2.2 * swell;
                pose.high += 0.04 * swell;
                pose.ribbons = (since / 0.1).clamp(0., 1.)
                    * ((DONE_TURN - since) / DONE_DRAWS_IN).clamp(0., 1.);
                pose.cage = 1.;
                pose.sweep = way * celebration(since).max(0.);
            }
        }
    }
    if let Some(gaze) = now.gaze.filter(|_| weight > 0.) {
        // The body turns to what it looks at, and the eyes add to it. Arcs stay where they are.
        let to = (gaze.to.0.clamp(-1., 1.), gaze.to.1.clamp(-1., 1.));
        let share = if still { 1. } else { LOOK_EYES };
        let follow = weight * (1. - pose.eyes.arc);
        pose.gaze.0 = mix(pose.gaze.0, to.0 * share, follow);
        pose.gaze.1 = mix(pose.gaze.1, to.1 * share, follow);
        if !still {
            pose.yaw += weight * (to.0 * LOOK_YAW - YAW);
            pose.pitch += weight * (-to.1 * LOOK_PITCH - PITCH / 2.);
        }
    }
    pose
}
