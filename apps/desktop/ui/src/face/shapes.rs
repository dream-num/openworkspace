//! The shapes of the agents' faces, which `scripts/desktop-faces.ts` takes out of the page's package: the cross
//! sections of a shape, the place of its eyes, and the room that ribbons keep around it. A unit is a hundredth of the
//! face's size. A shape is read when somebody first looks at it.

use std::sync::OnceLock;

static FACES: &[u8] = include_bytes!("faces.bin");

pub(super) type Point = (f64, f64);
/// A step of an outline, whose control points come before its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    Move(Point),
    Line(Point),
    Quadratic(Point, Point),
    Cubic(Point, Point, Point),
    Close,
}
pub(super) struct Outline {
    pub even_odd: bool,
    pub steps: Vec<Step>,
}
/// A cross section: where it lies on its axis, how far it stays inside the middle one, and its outline.
pub(super) struct Slice {
    pub at: f64,
    pub inset: f64,
    pub outline: usize,
}
/// The sections of one part of a body, from the front to the back and from side to side.
pub(super) struct Part {
    pub deep: Vec<Slice>,
    pub wide: Vec<Slice>,
}
/// The plane that an eye lies on: a point of it, and how much deeper it gets to the right and down.
pub(super) struct Plane {
    pub at: (f64, f64, f64),
    pub right: f64,
    pub down: f64,
}
/// The box around the body.
#[derive(Clone, Copy)]
pub(super) struct Room {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}
impl Room {
    pub fn middle(&self) -> Point {
        (
            f64::midpoint(self.left, self.right),
            f64::midpoint(self.top, self.bottom),
        )
    }
}
pub(super) struct Shape {
    pub seed: u32,
    pub room: Room,
    pub eye: f64,
    /// How much of its way an eye may go to the left, the right, up and down without leaving the body.
    pub reach: [f64; 4],
    pub eyes: [Point; 2],
    pub planes: [Plane; 2],
    /// The middle of the ribbons' hoops, and how far the body reaches from there: at work, and when it is done.
    pub hoops: Point,
    pub work: f64,
    pub cage: f64,
    pub outlines: Vec<Outline>,
    pub parts: Vec<Part>,
}

/// A shape's id, what the file says of it, and the shape once it was read.
type Entry = (&'static str, &'static [u8], OnceLock<Shape>);

/// The shape with this id of the page. None where the workspace is newer than the client and has more of them.
pub(super) fn shape(id: &str) -> Option<&'static Shape> {
    static SHAPES: OnceLock<Vec<Entry>> = OnceLock::new();
    let shapes = SHAPES.get_or_init(|| {
        let mut file = Reader(FACES);
        let ids: Vec<_> = (0..file.byte())
            .map(|_| {
                let length = file.count(Reader::byte);
                let id = std::str::from_utf8(file.take(length)).expect("a name of a face");
                (id, file.count(Reader::whole))
            })
            .collect();
        let body = |(id, length)| (id, file.take(length), OnceLock::new());
        ids.into_iter().map(body).collect()
    });
    let (_, bytes, read) = shapes.iter().find(|(known, ..)| *known == id)?;
    Some(read.get_or_init(|| Reader(bytes).shape()))
}

struct Reader(&'static [u8]);
impl Reader {
    fn take(&mut self, length: usize) -> &'static [u8] {
        let (taken, rest) = self.0.split_at(length);
        self.0 = rest;
        taken
    }
    fn byte(&mut self) -> u32 {
        self.take(1)[0].into()
    }
    fn number(&mut self) -> f64 {
        let bytes = self.take(4).try_into().expect("four bytes");
        f32::from_le_bytes(bytes).into()
    }
    fn numbers<const N: usize>(&mut self) -> [f64; N] {
        std::array::from_fn(|_| self.number())
    }
    fn whole(&mut self) -> u32 {
        let (mut whole, mut shift) = (0, 0);
        loop {
            let byte = self.byte();
            whole |= (byte & 127) << shift;
            shift += 7;
            if byte < 128 {
                return whole;
            }
        }
    }
    fn count(&mut self, read: impl Fn(&mut Self) -> u32) -> usize {
        read(self) as usize
    }
    /// The next point, as hundredths from the last one.
    fn point(&mut self, last: &mut (i32, i32)) -> Point {
        let mut signed = || {
            let whole = self.whole();
            (whole >> 1).cast_signed() ^ -(whole & 1).cast_signed()
        };
        last.0 += signed();
        last.1 += signed();
        (f64::from(last.0) / 100., f64::from(last.1) / 100.)
    }
    fn shape(mut self) -> Shape {
        let seed = self.whole();
        let [left, top, right, bottom, eye] = self.numbers();
        let reach = self.numbers();
        let [ax, ay, bx, by] = self.numbers();
        let mut plane = || {
            let [x, y, z, right, down] = self.numbers();
            Plane {
                at: (x, y, z),
                right,
                down,
            }
        };
        let planes = [plane(), plane()];
        let [x, y, work, cage] = self.numbers();
        let outlines = (0..self.whole()).map(|_| self.outline()).collect();
        let parts = (0..self.byte()).map(|_| Part {
            deep: self.slices(),
            wide: self.slices(),
        });
        let parts = parts.collect();
        Shape {
            seed,
            room: Room {
                left,
                top,
                right,
                bottom,
            },
            eye,
            reach,
            eyes: [(ax, ay), (bx, by)],
            planes,
            hoops: (x, y),
            work,
            cage,
            outlines,
            parts,
        }
    }
    fn slices(&mut self) -> Vec<Slice> {
        let slices = (0..self.byte()).map(|_| Slice {
            at: self.number(),
            inset: self.number(),
            outline: self.count(Self::whole),
        });
        slices.collect()
    }
    fn outline(&mut self) -> Outline {
        let even_odd = self.byte() == 1;
        let runs: Vec<_> = (0..self.whole())
            .map(|_| (self.byte(), self.whole()))
            .collect();
        let mut steps = Vec::with_capacity(runs.iter().map(|run| run.1 as usize).sum());
        let (mut last, mut control) = ((0, 0), (0., 0.));
        for (kind, count) in runs {
            for _ in 0..count {
                let from = (f64::from(last.0) / 100., f64::from(last.1) / 100.);
                let mut next = || self.point(&mut last);
                steps.push(match kind {
                    0 => Step::Move(next()),
                    1 => Step::Line(next()),
                    2 => {
                        control = next();
                        Step::Quadratic(control, next())
                    }
                    3 => Step::Cubic(next(), next(), next()),
                    // Goes on as the curve before it came in.
                    5 => {
                        control = (2. * from.0 - control.0, 2. * from.1 - control.1);
                        Step::Quadratic(control, next())
                    }
                    _ => Step::Close,
                });
            }
        }
        Outline { even_odd, steps }
    }
}
