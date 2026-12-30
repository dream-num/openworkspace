//! One frame of a face, flat on the screen, ported from Open Bot Avatar 0.4.0 (`render.ts`, MIT): the cross sections of
//! the body that the view shows, its eyes, the ribbons behind and before it, and the marks in place of it, from the
//! back to the front.

use super::{
    color::{Palette, Rgb},
    eyes::{self, Mark, Spot},
    motion::{Moment, Pose, pose},
    ribbons,
    shapes::{Outline, Plane, Point, Shape, Slice},
};

/// What a place becomes: `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Matrix(pub [f64; 6]);
impl Matrix {
    pub const SAME: Self = Self([1., 0., 0., 1., 0., 0.]);
    fn moved((x, y): Point) -> Self {
        Self([1., 0., 0., 1., x, y])
    }
    fn scaled(x: f64, y: f64) -> Self {
        Self([x, 0., 0., y, 0., 0.])
    }
    fn turned(angle: f64) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self([cos, sin, -sin, cos, 0., 0.])
    }
    /// The other first, then this.
    fn after(self, other: Self) -> Self {
        let ([a, b, c, d, e, f], [g, h, i, j, k, l]) = (self.0, other.0);
        Self([
            a * g + c * h,
            b * g + d * h,
            a * i + c * j,
            b * i + d * j,
            a * k + c * l + e,
            b * k + d * l + f,
        ])
    }
    fn around(self, (x, y): Point) -> Self {
        Self::moved((x, y)).after(self).after(Self::moved((-x, -y)))
    }
    pub fn at(&self, (x, y): Point) -> Point {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }
}

/// Something to draw.
pub(super) enum Drawn {
    /// In the color of the body.
    Section(&'static Outline, Matrix),
    /// A part of a mark in the same color, by half its width and height.
    Part(Point, Matrix),
    /// In the color of the eyes.
    Eye(Mark, Matrix),
    /// A piece of a ribbon with the gradient along it, where it lies.
    Ribbon {
        around: Vec<Point>,
        from: Point,
        to: Point,
        colors: [Rgb; 3],
    },
}

/// How the body is turned to whoever looks.
struct View {
    /// Sine and cosine of the turn to the side and of the tip.
    yaw: (f64, f64),
    pitch: (f64, f64),
    middle: Point,
}
impl View {
    fn facing(&self) -> f64 {
        self.yaw.1 * self.pitch.1
    }
    /// How much deeper on the screen something is a unit further to the side.
    fn aside(&self) -> f64 {
        -self.yaw.0 * self.pitch.1
    }
    /// Seen more from the front than from the side.
    fn front(&self) -> bool {
        self.yaw.1.abs() >= self.yaw.0.abs()
    }
    /// The plane across the front at this depth, and the one along the side at this place.
    fn across(&self, z: f64) -> Matrix {
        let ((sin, cos), (tip, up), (x, y)) = (self.yaw, self.pitch, self.middle);
        Matrix([
            cos,
            sin * tip,
            0.,
            up,
            x - cos * x + sin * z,
            y - up * y - sin * tip * x - cos * tip * z,
        ])
    }
    fn beside(&self, at: f64) -> Matrix {
        let ((sin, cos), (tip, up), (x, y)) = (self.yaw, self.pitch, self.middle);
        Matrix([
            -sin,
            cos * tip,
            0.,
            up,
            x + cos * (at - x),
            y - up * y + sin * tip * (at - x),
        ])
    }
    /// The plane that an eye lies on. None once it is turned away.
    fn eye(&self, plane: &Plane) -> Option<Matrix> {
        let ((sin, cos), (tip, up), (x, y, z)) = (self.yaw, self.pitch, plane.at);
        let shows = tip * -plane.down + up * (sin * plane.right + cos) > 1e-6;
        let Matrix([mut a, mut b, mut c, mut d, e, f]) =
            self.across(z - x * plane.right - y * plane.down);
        a += sin * plane.right;
        b -= cos * tip * plane.right;
        c += sin * plane.down;
        d -= cos * tip * plane.down;
        shows.then_some(Matrix([a, b, c, d, e, f]))
    }
    /// Whether a section shows, or lies behind the middle one.
    fn shows(&self, slice: &Slice) -> bool {
        let moves = self.yaw.0.hypot(self.yaw.1 * self.pitch.0);
        let inside = slice.inset * self.yaw.1.abs().min(self.pitch.1.abs());
        !self.front() || slice.inset <= 0. || slice.at.abs() * moves > inside
    }
}

/// The frame of a face `size` points wide.
pub(super) fn frame(
    shape: &'static Shape,
    now: &Moment,
    size: f64,
    palette: &Palette,
) -> Vec<Drawn> {
    let pose = pose(shape.seed, now);
    let middle = shape.room.middle();
    let left = ribbons::body(&pose);
    let foot = (middle.0, shape.room.bottom);
    let stretched = Matrix::turned(pose.roll.to_radians())
        .after(Matrix::scaled(pose.wide, pose.high))
        .around(foot);
    // The body shrinks toward its middle while it gives way to a mark.
    let root = Matrix::moved((0., pose.lift))
        .after(stretched)
        .after(Matrix::scaled(left, left).around(middle));
    let mut body = if left > 0. {
        body(shape, &pose, size)
    } else {
        vec![]
    };
    body.sort_by(|(a, _), (b, _)| a.total_cmp(b));

    let mut drawn = vec![];
    let mut front = vec![];
    let pieces = if now.still {
        vec![]
    } else {
        ribbons::pieces(shape, &pose)
    };
    for piece in pieces {
        let (tail, head) = piece.along;
        let middle = f64::midpoint(tail, head);
        let long = (piece.to.0 - piece.from.0).hypot(piece.to.1 - piece.from.1) > 0.01;
        // A piece too short for a gradient takes the color of its middle.
        let (colors, to) = if long {
            ([tail, middle, head], piece.to)
        } else {
            ([middle; 3], (piece.from.0 + 0.01, piece.from.1))
        };
        let ribbon = Drawn::Ribbon {
            around: piece.around,
            from: piece.from,
            to,
            colors: colors.map(|along| palette.at(piece.ribbon, along)),
        };
        if piece.front {
            front.push(ribbon);
        } else {
            drawn.push(ribbon);
        }
    }
    drawn.extend(body.into_iter().map(|(_, part)| match part {
        Drawn::Section(outline, matrix) => Drawn::Section(outline, root.after(matrix)),
        Drawn::Eye(mark, matrix) => Drawn::Eye(mark, root.after(matrix)),
        other => other,
    }));
    drawn.extend(front);
    let marks = ribbons::marks(shape.room, &pose, shape.seed, now.time, now.still);
    drawn.extend(marks.into_iter().map(|part| {
        let turn = Matrix::turned(part.turn).around(middle);
        let place = Matrix::moved(part.at).after(Matrix::scaled(part.scale, part.scale));
        Drawn::Part(part.half, turn.after(place))
    }));
    drawn
}

/// The sections and the eyes, each with how near it is.
fn body(shape: &'static Shape, pose: &Pose, size: f64) -> Vec<(f64, Drawn)> {
    let view = View {
        yaw: pose.yaw.sin_cos(),
        pitch: pose.pitch.sin_cos(),
        middle: shape.room.middle(),
    };
    let front = view.front();
    let depth = if front { view.facing() } else { view.aside() };
    let mut parts = vec![];
    for part in &shape.parts {
        let slices = if front { &part.deep } else { &part.wide };
        for slice in apart(slices, front, size).filter(|slice| view.shows(slice)) {
            let matrix = if front {
                view.across(slice.at)
            } else {
                view.beside(slice.at)
            };
            let section = Drawn::Section(&shape.outlines[slice.outline], matrix);
            parts.push((depth * slice.at, section));
        }
    }
    let (wide, high) = (eyes::WIDE * shape.eye, eyes::HIGH * shape.eye);
    let [left, right, up, down] = shape.reach;
    let (x, y) = pose.gaze;
    let gaze = (
        x * if x >= 0. { right } else { left } * 1.5 * shape.eye,
        y * if y >= 0. { down } else { up } * 1.1 * shape.eye,
    );
    for ((at, plane), squint) in shape.eyes.iter().zip(&shape.planes).zip(pose.squint) {
        let Some(matrix) = view.eye(plane) else {
            continue;
        };
        let lid = ((1. - pose.blink) * (1. - squint * 0.4)).max(0.09);
        let open = (high * lid).max(wide * 0.55);
        let mark = eyes::mark(
            pose.eyes,
            Spot {
                at: (at.0 + gaze.0, at.1 + gaze.1),
                wide,
                high,
                open,
                shift: (high - open) * 0.18,
            },
        );
        // A section through the middle of an eye comes before the whole of it: it counts from its near edge.
        let half = match mark {
            Mark::Pill { .. } => wide * 0.5,
            _ => wide * (eyes::ARC.0 + 0.5 * eyes::ARC.3),
        };
        let z = plane.at.2 + gaze.0 * plane.right + gaze.1 * plane.down;
        let near = if front {
            depth * z + depth.abs() * (plane.right.abs() * half + plane.down.abs() * high / 2.)
        } else {
            depth * (at.0 + gaze.0) + depth.abs() * half
        };
        parts.push((near + 1e-6, Drawn::Eye(mark, matrix)));
    }
    parts
}

/// The sections that are far enough from each other at this size to be seen, with the first, the last and the middle.
fn apart(slices: &[Slice], front: bool, size: f64) -> impl Iterator<Item = &Slice> {
    let gap = 75. / size.round();
    let (mut last, end) = (f64::NEG_INFINITY, slices.len().saturating_sub(1));
    slices.iter().enumerate().filter_map(move |(at, slice)| {
        let middle = front && slice.at == 0. && slice.inset == 0.;
        let kept = middle || at == 0 || at == end || slice.at - last >= gap;
        kept.then(|| {
            last = slice.at;
            slice
        })
    })
}
