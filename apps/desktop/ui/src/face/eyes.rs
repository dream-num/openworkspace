//! The outline of an eye, ported from Open Bot Avatar 0.4.0 (`eyes.ts`, MIT): the pill, the happy arc and the flat slit
//! of someone who waits, and every shape between them, mixed point by point.

use super::{
    motion::Eyes,
    shapes::{Point, Step},
};
use std::f64::consts::PI;

pub(super) const WIDE: f64 = 4.;
pub(super) const HIGH: f64 = 11.;
/// The arc, in shares of the eye: half its width, its foot, its top and the width of its line.
pub(super) const ARC: (f64, f64, f64, f64) = (0.72, 0.1, 0.42, 0.6);
/// Points around an outline.
const POINTS: usize = 40;

/// Where an eye is in this frame, on the plane it lies on.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    pub at: Point,
    pub wide: f64,
    pub high: f64,
    /// How high it is after a blink, and how far down that moves it.
    pub open: f64,
    pub shift: f64,
}
/// An eye as it is drawn: the pill and the arc as such, anything else by its outline.
#[derive(Clone, Debug)]
pub(super) enum Mark {
    Pill { corner: Point, size: Point },
    Arc(Spot),
    Between(Vec<Point>),
}

pub(super) fn mark(eyes: Eyes, spot: Spot) -> Mark {
    if eyes.arc >= 1. {
        return Mark::Arc(spot);
    }
    let (x, y) = spot.at;
    if eyes.arc <= 0. && eyes.slit <= 0. {
        let corner = (x - spot.wide / 2., y + spot.shift - spot.open / 2.);
        let size = (spot.wide, spot.open);
        return Mark::Pill { corner, size };
    }
    let happy = eyes.arc.clamp(0., 1.);
    let flat = eyes.slit.clamp(0., 1. - happy);
    let shapes = [
        (
            1. - happy - flat,
            pill(x, y + spot.shift, spot.wide, spot.open),
        ),
        (happy, arc(spot)),
        (flat, slit(spot)),
    ];
    let mut outline = vec![(0., 0.); POINTS];
    for (share, shape) in shapes {
        if share > 0. {
            for (point, (x, y)) in outline.iter_mut().zip(evenly(&shape)) {
                *point = (point.0 + x * share, point.1 + y * share);
            }
        }
    }
    Mark::Between(outline)
}
impl Mark {
    /// The way around it.
    pub fn steps(&self) -> Vec<Step> {
        match self {
            Self::Pill { corner, size } => {
                // How far a curve is pulled that stands for a quarter of a circle.
                const PULL: f64 = 0.552_284_75;
                let ((left, top), radius) = (*corner, size.0.min(size.1) / 2.);
                let (right, bottom) = (left + size.0, top + size.1);
                let pull = radius * (1. - PULL);
                vec![
                    Step::Move((left + radius, top)),
                    Step::Line((right - radius, top)),
                    Step::Cubic(
                        (right - pull, top),
                        (right, top + pull),
                        (right, top + radius),
                    ),
                    Step::Line((right, bottom - radius)),
                    Step::Cubic(
                        (right, bottom - pull),
                        (right - pull, bottom),
                        (right - radius, bottom),
                    ),
                    Step::Line((left + radius, bottom)),
                    Step::Cubic(
                        (left + pull, bottom),
                        (left, bottom - pull),
                        (left, bottom - radius),
                    ),
                    Step::Line((left, top + radius)),
                    Step::Cubic((left, top + pull), (left + pull, top), (left + radius, top)),
                    Step::Close,
                ]
            }
            Self::Arc(spot) => polygon(&arc(*spot)),
            Self::Between(outline) => through(outline),
        }
    }
}

/// A line through these points and back.
pub(super) fn polygon(points: &[Point]) -> Vec<Step> {
    let mut steps: Vec<Step> = points.iter().map(|point| Step::Line(*point)).collect();
    if let (Some(first), Some(point)) = (steps.first_mut(), points.first()) {
        *first = Step::Move(*point);
    }
    steps.push(Step::Close);
    steps
}
/// A smooth way through an outline: a curve for each point, which meet halfway.
fn through(outline: &[Point]) -> Vec<Step> {
    let count = outline.len();
    let half = |at: usize| {
        let ((ax, ay), (bx, by)) = (outline[at % count], outline[(at + 1) % count]);
        (f64::midpoint(ax, bx), f64::midpoint(ay, by))
    };
    let curves = (0..count).map(|at| Step::Quadratic(outline[at], half(at)));
    (std::iter::once(Step::Move(half(count - 1))).chain(curves))
        .chain([Step::Close])
        .collect()
}

/// As many points as an outline has, evenly along a closed line, from its first point on.
#[expect(clippy::cast_precision_loss, reason = "forty points")]
fn evenly(line: &[Point]) -> Vec<Point> {
    let after = |at: usize| line[(at + 1) % line.len()];
    let mut far = vec![0.];
    for (at, from) in line.iter().enumerate() {
        let to = after(at);
        far.push(far[at] + (to.0 - from.0).hypot(to.1 - from.1));
    }
    let mut at = 0;
    let point = |point: usize| {
        let along = point as f64 / POINTS as f64 * far[line.len()];
        while at < line.len() - 1 && far[at + 1] < along {
            at += 1;
        }
        let (from, to, length) = (line[at], after(at), far[at + 1] - far[at]);
        let share = if length > 0. {
            (along - far[at]) / length
        } else {
            0.
        };
        (
            from.0 + (to.0 - from.0) * share,
            from.1 + (to.1 - from.1) * share,
        )
    };
    (0..POINTS).map(point).collect()
}
/// Part of a circle in this many steps, its ends included.
fn turn(center: Point, radius: f64, from: f64, to: f64, steps: u8) -> impl Iterator<Item = Point> {
    (0..=steps).map(move |step| {
        let angle = from + (to - from) * f64::from(step) / f64::from(steps);
        (
            center.0 + angle.cos() * radius,
            center.1 + angle.sin() * radius,
        )
    })
}
/// The pill around a middle, from its top on, with the clock.
fn pill(x: f64, y: f64, wide: f64, high: f64) -> Vec<Point> {
    const QUARTER: f64 = PI / 2.;
    let radius = wide.min(high) / 2.;
    let (across, down) = (wide / 2. - radius, high / 2. - radius);
    let corner =
        |x: f64, y: f64, from: f64| turn((x, y), radius, from * QUARTER, (from + 1.) * QUARTER, 6);
    std::iter::once((x, y - high / 2.))
        .chain(corner(x + across, y - down, -1.))
        .chain(corner(x + across, y + down, 0.))
        .chain(corner(x - across, y + down, 1.))
        .chain(corner(x - across, y - down, 2.))
        .collect()
}
/// The happy arc: both edges of its line and its round ends, from the top on, with the clock.
fn arc(spot: Spot) -> Vec<Point> {
    let (half, foot) = (spot.wide * ARC.0, spot.at.1 + spot.high * ARC.1);
    let top = spot.at.1 - spot.high * ARC.2;
    let radius = spot.wide * ARC.3 / 2.;
    // The middle of the line at a share of it, and what points up from there.
    let at = |share: f64| {
        let rest = 1. - share;
        let y = (rest * rest + share * share) * foot + 2. * rest * share * top;
        let (tx, ty) = (2. * half, 2. * (2. * share - 1.) * (foot - top));
        let length = tx.hypot(ty);
        let x = spot.at.0 + half * (2. * share - 1.);
        ((x, y), (ty / length, -tx / length))
    };
    let edge = |from: f64, to: f64, side: f64| {
        (0..=8u8).map(move |step| {
            let ((x, y), (nx, ny)) = at(from + (to - from) * f64::from(step) / 8.);
            (x + nx * radius * side, y + ny * radius * side)
        })
    };
    let end = |share: f64| {
        let (middle, up) = at(share);
        let from = up.1.atan2(up.0) + if share > 0.5 { 0. } else { PI };
        turn(middle, radius, from, from + PI, 8)
    };
    (edge(0.5, 1., 1.).chain(end(1.)))
        .chain(edge(1., 0., -1.))
        .chain(end(0.))
        .chain(edge(0., 0.5, 1.))
        .collect()
}
/// The slit: thin, almost flat, and thinner in a blink.
fn slit(spot: Spot) -> Vec<Point> {
    let (sin, cos) = 0.2f64.sin_cos();
    let thick = spot.wide * 0.5 * (spot.open / spot.high).clamp(0.3, 1.);
    let points = pill(0., 0., spot.wide * 1.9, thick).into_iter();
    let turned =
        points.map(|(x, y)| (spot.at.0 + x * cos - y * sin, spot.at.1 + x * sin + y * cos));
    turned.collect()
}
