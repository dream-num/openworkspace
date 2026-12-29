//! What a state draws besides the body, ported from Open Bot Avatar 0.4.0 (`effects.ts`, MIT): the ribbons that fly
//! around it, and the marks it turns into, three dots or an exclamation mark.
//!
//! The ribbons ride hoops around the middle of the body, which are tipped out of the picture: a ribbon passes in front
//! of the body along the top and behind it along the bottom. Work has one hoop with three to five ribbons, a
//! celebration three with three each, which cross into a cage.

use super::{
    motion::{Pose, mix, noise, smooth},
    shapes::{Point, Room, Shape},
};
use std::f64::consts::{PI, TAU};

/// The numbers below are in the units that the ribbons were measured in. This is one of them.
const UNIT: f64 = 80. / 228.541;
const LANES: usize = 3;
const HOOPS: usize = 3;

/// A piece of a ribbon, in front of the body or behind it, with the ribbon's middle and share at both of its ends.
pub(super) struct Piece {
    pub around: Vec<Point>,
    pub front: bool,
    pub ribbon: usize,
    pub along: (f64, f64),
    pub from: Point,
    pub to: Point,
}
type Range = (f64, f64);
fn of(range: Range, share: f64) -> f64 {
    mix(range.0, range.1, share)
}

/// The ribbons of a pose.
pub(super) fn pieces(shape: &Shape, pose: &Pose) -> Vec<Piece> {
    let out = pose.ribbons.clamp(0., 1.);
    if out <= 0.01 {
        return vec![];
    }
    let seed = shape.seed;
    let caged = pose.cage >= 0.5;
    // The hoops hop and stretch with the body, and do not lean with it.
    let (foot, bottom) = (shape.room.middle().0, shape.room.bottom);
    let middle = (
        foot + pose.wide * (shape.hoops.0 - foot),
        bottom + pose.high * (shape.hoops.1 - bottom) + pose.lift,
    );
    let ring = 2. + if caged { shape.cage } else { shape.work };
    let mut pieces = vec![];
    for hoop in 0..if caged { HOOPS } else { 1 } {
        let at = index(hoop);
        let third = f64::from(u8::try_from(hoop).unwrap_or_default()) * PI / 3.;
        let roll = 0.157 + third + (noise(seed, 450 + at) - 0.5) * 0.24;
        let tilt = 0.386 + (noise(seed, 460 + at) - 0.5) * 0.08;
        let lanes = if caged {
            LANES
        } else {
            // From three to five, one for each half that it is above.
            let more = 2. * noise(seed, 47);
            LANES + usize::from(more >= 0.5) + usize::from(more >= 1.5)
        };
        let hoop = Hoop {
            seed,
            hoop,
            caged,
            middle,
            ring,
            lanes,
            roll: roll.sin_cos(),
            flat: tilt.sin(),
            depth: tilt.cos(),
        };
        for lane in 0..lanes {
            hoop.ribbon(lane, pose.sweep, out, &mut pieces);
        }
    }
    pieces
}
fn index(of: usize) -> i64 {
    i64::try_from(of).unwrap_or_default()
}
fn share(part: usize, whole: usize) -> f64 {
    let [part, whole] = [part, whole].map(|count| u32::try_from(count).unwrap_or_default());
    f64::from(part) / f64::from(whole)
}

struct Hoop {
    seed: u32,
    hoop: usize,
    caged: bool,
    middle: Point,
    ring: f64,
    lanes: usize,
    /// Sine and cosine of its roll in the picture.
    roll: (f64, f64),
    flat: f64,
    depth: f64,
}
/// A place along a ribbon: its middle, what points out of the hoop there, and half its width.
struct Place {
    at: Point,
    out: Point,
    half: f64,
    /// In front of the body.
    near: bool,
    along: f64,
}

impl Hoop {
    fn turned(&self, (x, y): Point) -> Point {
        let (sin, cos) = self.roll;
        (x * cos - y * sin, x * sin + y * cos)
    }
    #[expect(
        clippy::too_many_lines,
        reason = "one ribbon from its start to its outline"
    )]
    fn ribbon(&self, lane: usize, sweep: f64, out: f64, pieces: &mut Vec<Piece>) {
        /// Samples along a ribbon, and how many of them make a piece with a gradient of its own.
        const SAMPLES: usize = 24;
        const STRETCH: usize = 6;
        /// How far the piece behind goes on under the one in front, in radians.
        const UNDER: f64 = 0.02;
        const MANY: Range = (5.6, 7.4);
        let lot = |more: i64| {
            noise(
                self.seed,
                500 + (index(self.hoop * LANES + lane)) * 11 + more,
            )
        };
        let way = if sweep < 0. { -1. } else { 1. };
        // How long the sweep has been under way, by how far it is.
        let since = sweep.abs() / if self.caged { 15. } else { 6.3 };
        // They are let out one after another, lane by lane across the hoops.
        let order = if self.caged {
            lane * HOOPS + self.hoop
        } else {
            lane
        };
        let late = share(order, 1) * of((0.055, 0.105), lot(7));
        let life = since - late;
        if life <= 0. {
            return;
        }
        let before = sweep.abs() * (late / since);
        let radius =
            self.ring + share(lane, self.lanes - 1) * 38. * UNIT + 2.5 * lot(2) * UNIT * life;
        // The head goes its own share of the turn, and a little by itself. The tail trails as far as the head has gone,
        // up to its length.
        let travel =
            (sweep.abs() - before) * of((0.74, 0.94), lot(3)) + of((0.5, 1.1), lot(4)) * life;
        let head = way * (before + travel - 0.18 * lot(5));
        let back = 1. - (out * 1.25).clamp(0., 1.);
        let length = of((2.2, 3.4), lot(6)).min(travel) * (1. - back * back * (3. - 2. * back));
        if length <= 0.02 {
            return;
        }
        let few = match self.lanes {
            ..=3 => (8., 10.5),
            4 => (6.6, 8.6),
            _ => MANY,
        };
        let size = of(if self.caged { MANY } else { few }, lot(8));
        let near_head = (head.cos() * self.depth).clamp(0., 1.);
        let full = size
            * (1.7 * 1.98)
            * UNIT
            * (0.72 + 0.28 * near_head)
            * smooth(life / 0.34)
            * (1. - 0.72 * back * back);

        let angle = |along: f64| head - way * length * (1. - along);
        let mut along: Vec<f64> = (0..=SAMPLES).map(|at| share(at, SAMPLES)).collect();
        // Also exactly where it passes from one side of the body to the other, and a little before and after.
        let (low, high) = (head.min(head - way * length), head.max(head - way * length));
        let mut side = ((low - PI / 2.) / PI).ceil();
        while PI / 2. + side * PI < high {
            let at = 1. - (head - (PI / 2. + side * PI)) / (way * length);
            for at in [at - UNDER / length, at, at + UNDER / length] {
                if at > 0. && at < 1. {
                    along.push(at);
                }
            }
            side += 1.;
        }
        along.sort_by(f64::total_cmp);
        let mut places: Vec<Place> = along
            .into_iter()
            .map(|along| {
                let (sin, cos) = angle(along).sin_cos();
                let (x, y) = self.turned((sin, -cos * self.flat));
                let (nx, ny) = (sin * self.flat, -cos);
                let long = nx.hypot(ny);
                let long = if long == 0. { 1. } else { long };
                Place {
                    at: (self.middle.0 + radius * x, self.middle.1 + radius * y),
                    out: self.turned((nx / long, ny / long)),
                    half: 0.5 + 0.5 * along,
                    near: (angle(along) + way * 1e-6).cos() > 0.,
                    along,
                }
            })
            .collect();
        // Never wider than a third of its length in the picture, nor than its hoop is round there, where it would fold.
        let shown = places.windows(2).map(|two| {
            let (from, to) = (two[0].at, two[1].at);
            (to.0 - from.0).hypot(to.1 - from.1)
        });
        let full = full.min(0.34 * shown.sum::<f64>());
        for place in &mut places {
            let (sin, cos) = angle(place.along).sin_cos();
            let round = (cos * cos + self.flat * self.flat * sin * sin).powf(1.5);
            let bend = radius * round / self.flat;
            place.half = (place.half * (full / 2.)).min(0.9 * bend);
        }

        // Runs of places on one side of the body become pieces. Each goes on a little under the one drawn after it, so
        // that no seam shows.
        let last = places.len() - 1;
        let mut from = 0;
        for at in 1..=last {
            let turns = at < last && places[at].near != places[from].near;
            if at < last && !turns && at - from < STRETCH {
                continue;
            }
            let behind = !places[from].near;
            let end = if at < last && (!turns || behind) {
                at + 1
            } else {
                at
            };
            let start = if from > 0 && behind && places[from - 1].near {
                from - 1
            } else {
                from
            };
            let edge = |place: &Place, side: f64| {
                (
                    place.at.0 + side * place.out.0 * place.half,
                    place.at.1 + side * place.out.1 * place.half,
                )
            };
            let run = &places[start..=end];
            let mut around: Vec<Point> = run.iter().map(|place| edge(place, 1.)).collect();
            if end == last {
                around.extend(cap(&places[last], places[last - 1].at, true));
            }
            around.extend(run.iter().rev().map(|place| edge(place, -1.)));
            if start == 0 {
                around.extend(cap(&places[0], places[1].at, false));
            }
            pieces.push(Piece {
                around,
                front: places[from].near,
                ribbon: self.hoop * LANES + lane,
                along: (places[from].along, places[at].along),
                from: places[from].at,
                to: places[at].at,
            });
            from = at;
        }
    }
}
/// The round end of a ribbon, from one edge to the other. `other` is the place beside it.
fn cap(place: &Place, other: Point, ahead: bool) -> impl Iterator<Item = Point> {
    const STEPS: u8 = 7;
    let way = if ahead { 1. } else { -1. };
    let (tx, ty) = (way * (place.at.0 - other.0), way * (place.at.1 - other.1));
    let long = tx.hypot(ty);
    let long = if long == 0. { 1. } else { long };
    let (at, (nx, ny), half) = (place.at, place.out, place.half);
    (1..STEPS).map(move |step| {
        let (sin, cos) = (PI * f64::from(step) / f64::from(STEPS)).sin_cos();
        let (sin, cos) = (sin * way, cos * way);
        (
            at.0 + (nx * cos + tx / long * sin) * half,
            at.1 + (ny * cos + ty / long * sin) * half,
        )
    })
}

/// A part of a mark: half its width and its height, both ends round, and where its middle is, turned and scaled.
pub(super) struct Part {
    pub half: Point,
    pub at: Point,
    pub turn: f64,
    pub scale: f64,
}
/// The marks, which grow out of the body's middle just before the body is gone.
pub(super) fn marks(room: Room, pose: &Pose, seed: u32, time: f64, still: bool) -> Vec<Part> {
    let (x, y) = room.middle();
    let unit = (room.right - room.left)
        .min(room.bottom - room.top)
        .clamp(34., 78.);
    let time = time + noise(seed, 9) * 10.;
    let grown = |share: f64| smooth((share.clamp(0., 1.) - 0.45) / 0.55);
    let mut parts = vec![];
    let bang = grown(pose.bang);
    if bang > 0. {
        let (wide, high, dot) = (0.21 * unit, 0.5 * unit, 0.115 * unit);
        let whole = high + 0.1 * unit + 2. * dot;
        // A jump every few seconds, with a shake that dies away. The dot lags behind the bar.
        let alarm = (time.rem_euclid(2.6) / 2.6 / 0.3).min(1.);
        let (jump, turn) = if still {
            (0., 0.)
        } else {
            (
                (PI * alarm).sin(),
                0.2 * (TAU * 3. * alarm).sin() * (1. - alarm),
            )
        };
        let lift = -0.09 * unit * jump;
        let part = |half, down: f64| Part {
            half,
            at: (x, y + down * bang),
            turn,
            scale: bang,
        };
        parts.push(part((wide / 2., high / 2.), -whole / 2. + high / 2. + lift));
        parts.push(part((dot, dot), whole / 2. - dot + lift * 0.45));
    }
    let dots = grown(pose.dots);
    if dots > 0. {
        for (dot, beside) in [(0., -1.), (1., 0.), (2., 1.)] {
            // Each hops a beat after the one before it.
            let beat = (time - dot * 0.17_f64).rem_euclid(1.25) / 1.25;
            let hop = if !still && beat < 0.4 {
                (PI * (beat / 0.4)).sin()
            } else {
                0.
            };
            parts.push(Part {
                half: (0.1 * unit, 0.1 * unit),
                at: (
                    x + beside * 0.31 * unit * dots,
                    y - 0.16 * unit * hop * dots,
                ),
                turn: 0.,
                scale: dots * (1. + 0.12 * hop),
            });
        }
    }
    parts
}
/// How much of the body is left while it gives way to a mark.
pub(super) fn body(pose: &Pose) -> f64 {
    1. - smooth((pose.bang + pose.dots).clamp(0., 1.) / 0.55)
}
