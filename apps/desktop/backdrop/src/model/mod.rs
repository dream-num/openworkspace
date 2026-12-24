//! Reads and runs the network that tells a person from what is behind them: `selfie-landscape.tflite`, which the page
//! gives to MediaPipe (docs/licenses.md). It takes a picture of 256×144 points and says of each how surely it shows
//! somebody.
//!
//! - The file uses eleven operators, in few of their variants. This reads those and refuses every other, so that a new
//!   model is noticed by its test and is never computed wrongly.
//! - What an operator does is defined by TensorFlow Lite (`tensorflow/lite/kernels`), and `Convolution2DTransposeBias`
//!   by MediaPipe (`mediapipe/util/tflite/operations/transpose_conv_bias.cc`). `tests/masks.rs` compares the outcome
//!   with what MediaPipe itself answers.

mod file;
mod kernels;
mod read;

use kernels::{Around, Blend};

/// How large something the network passes on is: rows, columns, and values for each point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shape {
    pub rows: usize,
    pub columns: usize,
    pub depth: usize,
}
impl Shape {
    fn long(self) -> usize {
        self.rows * self.columns * self.depth
    }
}

/// What one operator does.
enum Work {
    /// Makes each point's values from all values of the points around it.
    Blend(Blend),
    /// Makes each value of a point from the same value of the points around it.
    Around(Around),
    /// As `Blend`, and each point becomes a square of this many points each way.
    Spread(Blend, usize),
    /// Bilinear, by the middles of the points.
    Enlarge,
    /// One value for each depth: its mean over the picture.
    Mean,
    Relu,
    HardSwish,
    Logistic,
    /// Adds two of the same size.
    Add,
    /// Weighs each depth of the first by the one value the second has for it.
    Weigh,
}

struct Step {
    work: Work,
    /// Where what it takes is kept. For those that take one, both are the same.
    from: [usize; 2],
    size: Shape,
    /// Where what it makes is kept: the place of the first where that is not needed any more.
    to: usize,
    made: Shape,
}

pub struct Network {
    steps: Vec<Step>,
    /// How much each place has to hold.
    places: Vec<usize>,
    takes: (usize, Shape),
    gives: (usize, Shape),
}

/// Where a network keeps what it works on. It is made once and used for every picture.
pub struct Room {
    places: Vec<Vec<f32>>,
    aside: Vec<f32>,
}

impl Network {
    /// Reads the file, or says what in it is not known here.
    pub fn read(file: &[u8]) -> Result<Self, String> {
        read::network(file)
    }

    pub fn takes(&self) -> Shape {
        self.takes.1
    }
    pub fn gives(&self) -> Shape {
        self.gives.1
    }

    pub fn room(&self) -> Room {
        Room {
            places: self.places.iter().map(|long| vec![0.; *long]).collect(),
            aside: Vec::new(),
        }
    }

    /// Fills in what the network takes, runs it, and answers what it gives.
    pub fn run<'a>(&self, room: &'a mut Room, fill: impl FnOnce(&mut [f32])) -> &'a [f32] {
        let (place, size) = self.takes;
        fill(&mut room.places[place][..size.long()]);
        self.steps(room);
        &room.places[self.gives.0][..self.gives.1.long()]
    }

    /// The same work for each kind of processor: most of those with x86 can add and multiply eight values at once, and
    /// the program is built for those that cannot.
    fn steps(&self, room: &mut Room) {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")
        {
            #[target_feature(enable = "avx2,fma")]
            fn wide(network: &Network, room: &mut Room) {
                for step in &network.steps {
                    step.run::<true>(room);
                }
            }
            // SAFETY: the processor has both, which was asked just now.
            return unsafe { wide(self, room) };
        }
        for step in &self.steps {
            // Every processor of the other kind has it.
            step.run::<{ cfg!(target_arch = "aarch64") }>(room);
        }
    }
}

impl Step {
    /// `FUSED` says that the processor multiplies and adds in one go.
    #[inline(always)]
    fn run<const FUSED: bool>(&self, room: &mut Room) {
        let (size, made) = (self.size, self.made);
        let mut to = std::mem::take(&mut room.places[self.to]);
        let into = &mut to[..made.long()];
        let (places, aside) = (&room.places, &mut room.aside);
        let first = || &places[self.from[0]][..size.long()];
        let second = &places[self.from[1]];
        match &self.work {
            Work::Blend(blend) => blend.run::<FUSED>(first(), size, into, made, aside),
            Work::Around(around) => around.run::<FUSED>(first(), size, into, made),
            Work::Spread(blend, by) => {
                kernels::spread::<FUSED>(blend, *by, first(), size, into, made, aside);
            }
            Work::Enlarge => kernels::enlarge(first(), size, into, made),
            Work::Mean => kernels::mean(first(), size.depth, into),
            // What keeps the size works on the values where they are, or on a copy where they are still needed.
            same => {
                if self.to != self.from[0] {
                    into.copy_from_slice(first());
                }
                match same {
                    Work::Relu => kernels::relu(into),
                    Work::HardSwish => kernels::hard_swish(into),
                    Work::Logistic => kernels::logistic(into),
                    Work::Add => kernels::add(into, &second[..size.long()]),
                    _ => kernels::weigh(into, &second[..size.depth]),
                }
            }
        }
        room.places[self.to] = to;
    }
}
