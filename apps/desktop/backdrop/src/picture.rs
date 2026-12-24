//! Pictures as cameras give them and encoders take them: light for each point, and two colours for each square of four
//! (I420). A person's picture stays in this form from the camera to the encoder, so nothing is converted twice.

/// One of the three planes of a picture that somebody else holds.
pub struct Plane<'a> {
    pub points: &'a mut [u8],
    /// How far the next row is.
    pub stride: usize,
}
/// Light, blue and red.
pub type Canvas<'a> = [Plane<'a>; 3];

/// Red, green and blue as light and the two colours, as the library that sends reads them (BT.601).
pub(crate) fn colour([red, green, blue]: [f32; 3]) -> [u8; 3] {
    [
        16. + 0.256_788 * red + 0.504_129 * green + 0.097_906 * blue,
        128. - 0.148_223 * red - 0.290_993 * green + 0.439_216 * blue,
        128. + 0.439_216 * red - 0.367_788 * green - 0.071_427 * blue,
    ]
    .map(|part| (part + 0.5) as u8)
}

/// The way back: red, green and blue, which may lie a little outside of what can be shown.
fn shown(light: u8, blue: u8, red: u8) -> [f32; 3] {
    let light = 1.164_383 * (f32::from(light) - 16.);
    let (blue, red) = (f32::from(blue) - 128., f32::from(red) - 128.);
    [
        light + 1.596_027 * red,
        light - 0.391_762 * blue - 0.812_968 * red,
        light + 2.017_232 * blue,
    ]
}

/// How long and how high the plane of a picture of this size is.
pub(crate) fn plane((width, height): (usize, usize), index: usize) -> (usize, usize) {
    if index == 0 {
        (width, height)
    } else {
        (width / 2, height / 2)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    size: (usize, usize),
    planes: [Vec<u8>; 3],
}

impl Picture {
    /// The largest even size within this one: a colour is for two points each way.
    pub fn even((width, height): (usize, usize)) -> (usize, usize) {
        (width & !1, height & !1)
    }

    /// Of three bytes for each point, red, green and blue, row after row without a gap.
    pub fn of(width: usize, height: usize, points: &[u8]) -> Option<Self> {
        let size = Self::even((width, height));
        if size.0 == 0 || size.1 == 0 || points.len() < width * height * 3 {
            return None;
        }
        let mut made = Self::default();
        made.resize(size);
        let at = |column: usize, row: usize| {
            let at = (row * width + column) * 3;
            [points[at], points[at + 1], points[at + 2]].map(f32::from)
        };
        for row in 0..size.1 {
            for column in 0..size.0 {
                made.planes[0][row * size.0 + column] = colour(at(column, row))[0];
            }
        }
        let half = size.0 / 2;
        for row in 0..size.1 / 2 {
            for column in 0..half {
                let (x, y) = (column * 2, row * 2);
                let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
                let mean =
                    std::array::from_fn(|part| four.map(|it| it[part]).iter().sum::<f32>() / 4.);
                let [_, blue, red] = colour(mean);
                made.planes[1][row * half + column] = blue;
                made.planes[2][row * half + column] = red;
            }
        }
        Some(made)
    }

    pub fn size(&self) -> (usize, usize) {
        self.size
    }

    /// Takes another size. What it shows is to be written then.
    pub fn resize(&mut self, size: (usize, usize)) {
        self.size = Self::even(size);
        for (index, points) in self.planes.iter_mut().enumerate() {
            let (width, height) = plane(self.size, index);
            points.resize(width * height, 0);
        }
    }

    /// What is seen, as a window draws it: blue, green, red and opacity for each point, row after row without a gap.
    pub fn seen(&self) -> Vec<u8> {
        let (width, height) = self.size;
        let [light, blue, red] = &self.planes;
        let mut points = Vec::with_capacity(width * height * 4);
        for row in 0..height {
            for column in 0..width {
                let half = row / 2 * (width / 2) + column / 2;
                let [red, green, blue] = shown(light[row * width + column], blue[half], red[half]);
                points.extend([blue, green, red, 255.].map(|part| (part + 0.5) as u8));
            }
        }
        points
    }

    pub(crate) fn points(&self, index: usize) -> (&[u8], (usize, usize)) {
        (&self.planes[index], plane(self.size, index))
    }

    pub fn canvas(&mut self) -> Canvas<'_> {
        let across = self.size.0;
        let mut index = 0;
        self.planes.each_mut().map(|points| {
            let stride = plane((across, 0), index).0;
            index += 1;
            Plane { points, stride }
        })
    }
}

/// Makes a plane smaller: each point is the mean of those it stands for. `from` names where in it the part begins that
/// is taken, and how large that is.
pub(crate) fn shrink(
    points: &[u8],
    across: usize,
    from: ((usize, usize), (usize, usize)),
    to: &mut [u8],
    size: (usize, usize),
    sums: &mut Vec<u32>,
) {
    let ((left, top), (width, height)) = from;
    let part = |at: usize, long: usize, made: usize| {
        let first = at * long / made;
        first..((at + 1) * long / made).max(first + 1)
    };
    for (row, to) in to.chunks_exact_mut(size.0).enumerate().take(size.1) {
        let rows = part(row, height, size.1);
        let high = rows.len();
        sums.clear();
        sums.resize(width, 0);
        for row in rows {
            let from = &points[(top + row) * across + left..][..width];
            for (sum, point) in sums.iter_mut().zip(from) {
                *sum += u32::from(*point);
            }
        }
        for (column, to) in to.iter_mut().enumerate() {
            let columns = part(column, width, size.0);
            let many = (columns.len() * high) as u32;
            *to = ((sums[columns].iter().sum::<u32>() + many / 2) / many) as u8;
        }
    }
}

/// Makes a plane larger, row by row, bilinear by the middles of the points.
#[derive(Default)]
pub(crate) struct Stretch {
    from: (usize, usize),
    to: (usize, usize),
    /// Between which two points each one lies, and how close to the second, of 256.
    columns: Vec<(u32, u32, u32)>,
    /// The two rows of the small plane between which the last row lay, as long as the large one's.
    kept: [(Option<usize>, Vec<u16>); 2],
}
fn between(at: usize, long: usize, made: usize) -> (usize, usize, u32) {
    let place = ((at as f32 + 0.5) * long as f32 / made as f32 - 0.5).max(0.);
    let first = (place as usize).min(long - 1);
    let part = ((place - first as f32) * 256.) as u32;
    (first, (first + 1).min(long - 1), part.min(256))
}
impl Stretch {
    /// Gets ready for another plane, of this size, which becomes one of that size.
    pub fn begin(&mut self, from: (usize, usize), to: (usize, usize)) {
        if (self.from, self.to) != (from, to) {
            (self.from, self.to) = (from, to);
            let columns = (0..to.0).map(|column| between(column, from.0, to.0));
            let columns = columns.map(|(one, two, part)| (one as u32, two as u32, part));
            self.columns = columns.collect();
        }
        for kept in &mut self.kept {
            kept.0 = None;
        }
    }

    /// One row of the large plane.
    pub fn row(&mut self, points: &[u8], row: usize, to: &mut [u8]) {
        if self.from == self.to {
            return to.copy_from_slice(&points[row * self.to.0..][..self.to.0]);
        }
        let (above, below, down) = between(row, self.from.1, self.to.1);
        // What was the lower one is the upper one now.
        if self.kept[0].0 != Some(above) {
            self.kept.swap(0, 1);
        }
        for (kept, row) in self.kept.iter_mut().zip([above, below]) {
            if kept.0 != Some(row) {
                let from = &points[row * self.from.0..][..self.from.0];
                let across = self.columns.iter().map(|(one, two, part)| {
                    let (one, two) = (from[*one as usize], from[*two as usize]);
                    (u32::from(one) * (256 - part) + u32::from(two) * part) as u16
                });
                kept.1.clear();
                kept.1.extend(across);
                kept.0 = Some(row);
            }
        }
        let [(_, above), (_, below)] = &self.kept;
        for ((to, above), below) in to.iter_mut().zip(above).zip(below) {
            let sum = u32::from(*above) * (256 - down) + u32::from(*below) * down;
            *to = ((sum + (1 << 15)) >> 16) as u8;
        }
    }
}

/// How many points the network looks at.
pub(crate) const SEEN: (usize, usize) = (256, 144);

/// The whole picture as the network takes it: small, red, green and blue, each from 0 to 1.
#[derive(Default)]
pub struct Sample {
    planes: [Vec<u8>; 3],
    sums: Vec<u32>,
}
impl Sample {
    pub fn take(&mut self, picture: &Picture) {
        for (index, small) in self.planes.iter_mut().enumerate() {
            let (points, size) = picture.points(index);
            small.resize(SEEN.0 * SEEN.1, 0);
            shrink(points, size.0, ((0, 0), size), small, SEEN, &mut self.sums);
        }
    }
    pub fn fill(&self, to: &mut [f32]) {
        let [light, blue, red] = &self.planes;
        let points = to.as_chunks_mut::<3>().0.iter_mut();
        for (((to, light), blue), red) in points.zip(light).zip(blue).zip(red) {
            *to = shown(*light, *blue, *red);
            for part in to {
                *part = (*part * (1. / 255.)).clamp(0., 1.);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_the_way_to_planes_and_back() {
        for colour in [[0, 0, 0], [255, 255, 255], [200, 40, 90], [12, 180, 240]] {
            let picture = Picture::of(512, 288, &colour.repeat(512 * 288)).unwrap();
            let (mut sample, mut seen) = (Sample::default(), vec![0.; SEEN.0 * SEEN.1 * 3]);
            sample.take(&picture);
            sample.fill(&mut seen);
            for (at, part) in colour.iter().enumerate() {
                let far = (seen[3000 + at] * 255. - f32::from(*part)).abs();
                assert!(far < 2.5, "{colour:?}: {far}");
            }
            let shown = &picture.seen()[4000..4004];
            for (shown, meant) in shown.iter().zip([colour[2], colour[1], colour[0], 255]) {
                assert!(
                    shown.abs_diff(meant) < 3,
                    "{colour:?}: {shown} and not {meant}"
                );
            }
        }
    }

    #[test]
    fn a_smaller_plane_shows_the_mean_of_what_it_stands_for() {
        let points: Vec<u8> = (0..6 * 4)
            .map(|at| if at % 6 < 3 { 10 } else { 50 })
            .collect();
        let (mut small, mut sums) = ([0; 4], vec![]);
        shrink(&points, 6, ((0, 0), (6, 4)), &mut small, (2, 2), &mut sums);
        assert_eq!(small, [10, 50, 10, 50]);
        // A part of it alone.
        shrink(&points, 6, ((2, 1), (2, 2)), &mut small, (1, 1), &mut sums);
        assert_eq!(small[0], 30);
    }

    #[test]
    fn a_larger_plane_goes_from_one_point_to_the_next() {
        let mut stretch = Stretch::default();
        stretch.begin((2, 2), (4, 4));
        let mut made = vec![];
        for row in 0..4 {
            let mut to = [0; 4];
            stretch.row(&[0, 100, 100, 200], row, &mut to);
            made.push(to);
        }
        let expected = [
            [0, 25, 75, 100],
            [25, 50, 100, 125],
            [75, 100, 150, 175],
            [100, 125, 175, 200],
        ];
        assert_eq!(made, expected);
    }
}
