//! The operators themselves. They are written so that the compiler does eight or sixteen values at once: outputs are
//! made in blocks of a fixed size, from several points together.

use super::Shape;

/// Which points around one it is made from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Window {
    pub rows: usize,
    pub columns: usize,
    /// How far the next one is, both ways.
    pub step: usize,
    /// Zeros are thought around the picture, so that it is made smaller by the steps alone (`SAME`).
    pub fills: bool,
}
impl Window {
    /// How many zeros are thought before the first row or column. The larger half stands at the end.
    fn before(self, long: usize, made: usize, window: usize) -> usize {
        if !self.fills {
            return 0;
        }
        ((made - 1) * self.step + window).saturating_sub(long) / 2
    }
}

/// Adds a product.
#[inline(always)]
fn plus<const FUSED: bool>(sum: f32, one: f32, other: f32) -> f32 {
    // Where the processor cannot do both at once, asking for it would call a function for every number.
    if FUSED {
        one.mul_add(other, sum)
    } else {
        sum + one * other
    }
}

/// How many outputs are made at once.
const LARGE: usize = 16;
const SMALL: usize = 8;
/// From how many points.
const POINTS: usize = 4;

/// Makes `N` outputs of `P` points.
#[inline(always)]
fn block<const P: usize, const N: usize, const FUSED: bool>(
    points: [&[f32]; P],
    weights: &[f32],
    added: &[f32; N],
) -> [[f32; N]; P] {
    let mut sums = [*added; P];
    let (weights, _) = weights.as_chunks::<N>();
    let points = points.map(|point| &point[..weights.len()]);
    for (at, weights) in weights.iter().enumerate() {
        for (sums, point) in sums.iter_mut().zip(points) {
            let value = point[at];
            for (sum, weight) in sums.iter_mut().zip(weights) {
                *sum = plus::<FUSED>(*sum, value, *weight);
            }
        }
    }
    sums
}

/// A convolution: each output of a point is a sum over all values around it.
pub struct Blend {
    pub window: Window,
    /// How many values one output is made from.
    values: usize,
    outputs: usize,
    /// By blocks of outputs, and in each by value.
    weights: Vec<f32>,
    added: Vec<f32>,
}
impl Blend {
    pub fn new(window: Window, weights: &[f32], added: &[f32]) -> Self {
        let outputs = added.len();
        let values = weights.len() / outputs;
        let mut packed = Vec::new();
        let mut extended = added.to_vec();
        extended.resize(outputs.next_multiple_of(SMALL), 0.);
        for (first, long) in blocks(outputs) {
            for value in 0..values {
                let of = |output| weights.get(output * values + value).copied();
                packed.extend((first..first + long).map(|output| of(output).unwrap_or(0.)));
            }
        }
        Self {
            window,
            values,
            outputs,
            weights: packed,
            added: extended,
        }
    }

    #[inline(always)]
    pub fn run<const FUSED: bool>(
        &self,
        from: &[f32],
        size: Shape,
        to: &mut [f32],
        made: Shape,
        aside: &mut Vec<f32>,
    ) {
        if (self.window.rows, self.window.columns, self.window.step) == (1, 1, 1) {
            return self.points::<FUSED>(from, to);
        }
        for (row, to) in to.chunks_exact_mut(made.columns * made.depth).enumerate() {
            self.gather(from, size, made, row, aside);
            self.points::<FUSED>(aside, to);
        }
    }

    /// Lays the values around each point of a row one behind the other, so that the rest is the same as for a window
    /// of one point.
    fn gather(&self, from: &[f32], size: Shape, made: Shape, row: usize, to: &mut Vec<f32>) {
        let window = self.window;
        let above = window.before(size.rows, made.rows, window.rows);
        let left = window.before(size.columns, made.columns, window.columns);
        to.clear();
        for column in 0..made.columns {
            for down in 0..window.rows {
                for across in 0..window.columns {
                    let row = (row * window.step + down).checked_sub(above);
                    let column = (column * window.step + across).checked_sub(left);
                    match (row, column) {
                        (Some(row), Some(column)) if row < size.rows && column < size.columns => {
                            let at = (row * size.columns + column) * size.depth;
                            to.extend_from_slice(&from[at..at + size.depth]);
                        }
                        _ => to.resize(to.len() + size.depth, 0.),
                    }
                }
            }
        }
    }

    #[inline(always)]
    fn points<const FUSED: bool>(&self, from: &[f32], to: &mut [f32]) {
        let (four, rest) = {
            let points = to.len() / self.outputs / POINTS * POINTS;
            to.split_at_mut(points * self.outputs)
        };
        let mut points = from.chunks_exact(self.values);
        for to in four.chunks_exact_mut(self.outputs * POINTS) {
            let points: [&[f32]; POINTS] = std::array::from_fn(|_| points.next().unwrap());
            self.some::<POINTS, FUSED>(points, to);
        }
        for to in rest.chunks_exact_mut(self.outputs) {
            self.some::<1, FUSED>([points.next().unwrap()], to);
        }
    }

    #[inline(always)]
    fn some<const P: usize, const FUSED: bool>(&self, points: [&[f32]; P], to: &mut [f32]) {
        for (first, long) in blocks(self.outputs) {
            let weights = &self.weights[first * self.values..][..long * self.values];
            let added = &self.added[first..];
            if long == LARGE {
                let sums = block::<P, LARGE, FUSED>(points, weights, added.first_chunk().unwrap());
                for (sums, to) in sums.iter().zip(to.chunks_exact_mut(self.outputs)) {
                    to[first..][..LARGE].copy_from_slice(sums);
                }
            } else {
                let sums = block::<P, SMALL, FUSED>(points, weights, added.first_chunk().unwrap());
                for (sums, to) in sums.iter().zip(to.chunks_exact_mut(self.outputs)) {
                    let to = &mut to[first..];
                    let long = to.len().min(SMALL);
                    to[..long].copy_from_slice(&sums[..long]);
                }
            }
        }
    }
}

/// How so many outputs are divided: where each block begins, and how long it is.
#[inline(always)]
fn blocks(outputs: usize) -> impl Iterator<Item = (usize, usize)> {
    let large = outputs / LARGE;
    let small = (outputs - large * LARGE).div_ceil(SMALL);
    let of = |count, first, long| (0..count).map(move |at| (first + at * long, long));
    of(large, 0, LARGE).chain(of(small, large * LARGE, SMALL))
}

/// Each point of `from` becomes a square of `by` points each way, whose values are the outputs of `blend`.
#[inline(always)]
pub fn spread<const FUSED: bool>(
    blend: &Blend,
    by: usize,
    from: &[f32],
    size: Shape,
    to: &mut [f32],
    made: Shape,
    aside: &mut Vec<f32>,
) {
    let long = size.columns * by * by;
    aside.resize(long, 0.);
    let rows = from.chunks_exact(size.columns * size.depth);
    for (from, to) in rows.zip(to.chunks_exact_mut(made.columns * by)) {
        blend.points::<FUSED>(from, &mut aside[..long]);
        for (column, square) in aside[..long].chunks_exact(by * by).enumerate() {
            for (down, across) in square.chunks_exact(by).enumerate() {
                to[down * made.columns + column * by..][..by].copy_from_slice(across);
            }
        }
    }
}

/// A convolution of each depth for itself.
pub struct Around {
    window: Window,
    /// By place in the window, and for each by depth.
    weights: Vec<f32>,
    added: Vec<f32>,
}
impl Around {
    pub fn new(window: Window, weights: &[f32], added: &[f32]) -> Self {
        let (weights, added) = (weights.to_vec(), added.to_vec());
        Self {
            window,
            weights,
            added,
        }
    }

    #[inline(always)]
    pub fn run<const FUSED: bool>(&self, from: &[f32], size: Shape, to: &mut [f32], made: Shape) {
        let (window, depth) = (self.window, size.depth);
        let above = window.before(size.rows, made.rows, window.rows);
        let left = window.before(size.columns, made.columns, window.columns);
        for (row, to) in to.chunks_exact_mut(made.columns * depth).enumerate() {
            for to in to.chunks_exact_mut(depth) {
                to.copy_from_slice(&self.added);
            }
            for down in 0..window.rows {
                let Some(at) = (row * window.step + down).checked_sub(above) else {
                    continue;
                };
                if at >= size.rows {
                    continue;
                }
                let from = &from[at * size.columns * depth..][..size.columns * depth];
                let weights = &self.weights[down * window.columns * depth..];
                for (column, to) in to.chunks_exact_mut(depth).enumerate() {
                    for across in 0..window.columns {
                        let Some(at) = (column * window.step + across).checked_sub(left) else {
                            continue;
                        };
                        if at >= size.columns {
                            continue;
                        }
                        let from = &from[at * depth..][..depth];
                        let weights = &weights[across * depth..][..depth];
                        for ((sum, value), weight) in to.iter_mut().zip(from).zip(weights) {
                            *sum = plus::<FUSED>(*sum, *value, *weight);
                        }
                    }
                }
            }
        }
    }
}

#[inline(always)]
pub fn relu(values: &mut [f32]) {
    for value in values {
        *value = value.max(0.);
    }
}
#[inline(always)]
pub fn hard_swish(values: &mut [f32]) {
    for value in values {
        *value *= (*value + 3.).clamp(0., 6.) * (1. / 6.);
    }
}
#[inline(always)]
pub fn logistic(values: &mut [f32]) {
    for value in values {
        *value = 1. / (1. + (-*value).exp());
    }
}
#[inline(always)]
pub fn add(values: &mut [f32], others: &[f32]) {
    for (value, other) in values.iter_mut().zip(others) {
        *value += other;
    }
}
#[inline(always)]
pub fn weigh(values: &mut [f32], by: &[f32]) {
    for values in values.chunks_exact_mut(by.len()) {
        for (value, by) in values.iter_mut().zip(by) {
            *value *= by;
        }
    }
}
#[inline(always)]
pub fn mean(from: &[f32], depth: usize, to: &mut [f32]) {
    to.fill(0.);
    for from in from.chunks_exact(depth) {
        for (sum, value) in to.iter_mut().zip(from) {
            *sum += value;
        }
    }
    let one = depth as f32 / from.len() as f32;
    for sum in to {
        *sum *= one;
    }
}

/// Between which two of `long` points a point of the larger picture lies, and how close to the second.
fn between(at: usize, long: usize, made: usize) -> (usize, usize, f32) {
    let place = (at as f32 + 0.5) * (long as f32 / made as f32) - 0.5;
    let first = place.floor().max(0.);
    let second = (place.ceil() as usize).min(long - 1);
    (first as usize, second, place - first)
}

#[inline(always)]
pub fn enlarge(from: &[f32], size: Shape, to: &mut [f32], made: Shape) {
    let depth = size.depth;
    let columns: Vec<_> = (0..made.columns)
        .map(|column| between(column, size.columns, made.columns))
        .collect();
    for (row, to) in to.chunks_exact_mut(made.columns * depth).enumerate() {
        let (above, below, down) = between(row, size.rows, made.rows);
        let row = |row: usize| &from[row * size.columns * depth..][..size.columns * depth];
        let (above, below) = (row(above), row(below));
        for (to, (left, right, across)) in to.chunks_exact_mut(depth).zip(&columns) {
            let one = &above[left * depth..][..depth];
            let two = &above[right * depth..][..depth];
            let three = &below[left * depth..][..depth];
            let four = &below[right * depth..][..depth];
            let (one_by, two_by) = ((1. - down) * (1. - across), (1. - down) * across);
            let (three_by, four_by) = (down * (1. - across), down * across);
            for at in 0..depth {
                to[at] =
                    one[at] * one_by + two[at] * two_by + three[at] * three_by + four[at] * four_by;
            }
        }
    }
}
