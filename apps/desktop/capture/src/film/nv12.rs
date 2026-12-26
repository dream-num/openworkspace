//! The points of a film on Windows, as its encoders and decoders have them: the light of every point, and for four of
//! them together one pair of colours. What the system has for turning them into those of a screen also changes how many
//! pictures a second a film has, and when each is seen. So it is done here.

/// How light and colours are told apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    /// By how much red and blue count for the light.
    parts: (f32, f32),
    /// Every value a byte has is used, and not those from 16 to 235 and 240 alone.
    full: bool,
}
impl Colours {
    pub const SMALL: Self = Self {
        parts: (0.299, 0.114),
        full: false,
    };
    pub const LARGE: Self = Self {
        parts: (0.2126, 0.0722),
        full: false,
    };
    /// What a film has that says nothing about it, as browsers take it.
    #[cfg(windows)]
    pub fn usual(height: u32) -> Self {
        if height < 720 {
            Self::SMALL
        } else {
            Self::LARGE
        }
    }
    pub fn full(self, full: bool) -> Self {
        Self { full, ..self }
    }
    /// The darkest light, and how much of a byte light and colours use.
    fn range(self) -> (f32, f32, f32) {
        if self.full {
            (0., 1., 1.)
        } else {
            (16., 219. / 255., 224. / 255.)
        }
    }
}
/// A number with sixteen bits after the point.
fn fixed(value: f32) -> i32 {
    (value * 65_536.).round() as i32
}

/// Takes a picture with four bytes a point, blue first. Both sides are even.
pub fn pack(points: &[u8], width: usize, colours: Colours, to: &mut [u8]) {
    let (red, blue) = colours.parts;
    let green = 1. - red - blue;
    let (dark, light, tint) = colours.range();
    let light = [blue, green, red].map(|part| fixed(part * light));
    let to_blue = tint / 2. / (1. - blue);
    let to_red = tint / 2. / (1. - red);
    // Of the sums of four points.
    let sum = |blue: f32, green: f32, red: f32| [blue, green, red].map(|part| fixed(part / 4.));
    let blues = sum((1. - blue) * to_blue, -green * to_blue, -red * to_blue);
    let reds = sum(-blue * to_red, -green * to_red, (1. - red) * to_red);
    let dark = fixed(dark) + 32_768;

    let height = points.len() / 4 / width;
    let (lights, tints) = to.split_at_mut(width * height);
    let points = points.as_chunks::<4>().0;
    for (to, point) in lights.iter_mut().zip(points) {
        let sum: i32 = (0..3).map(|at| light[at] * i32::from(point[at])).sum();
        *to = ((sum + dark) >> 16) as u8;
    }
    let rows = points.chunks_exact(width * 2);
    for (to, rows) in tints.chunks_exact_mut(width).zip(rows) {
        let (upper, lower) = rows.split_at(width);
        let four = upper
            .as_chunks::<2>()
            .0
            .iter()
            .zip(lower.as_chunks::<2>().0);
        for (to, (upper, lower)) in to.as_chunks_mut::<2>().0.iter_mut().zip(four) {
            let sum = |at: usize| {
                let both = |two: &[[u8; 4]; 2]| i32::from(two[0][at]) + i32::from(two[1][at]);
                both(upper) + both(lower)
            };
            let four = [sum(0), sum(1), sum(2)];
            let tint = |by: [i32; 3]| {
                let sum: i32 = (0..3).map(|at| by[at] * four[at]).sum();
                ((sum + (128 << 16) + 32_768) >> 16).clamp(0, 255) as u8
            };
            *to = [tint(blues), tint(reds)];
        }
    }
}

/// Where in what a decoder gives the picture lies. Encoders fill the sides up to whole blocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lies {
    /// Bytes from one row to the next.
    pub stride: usize,
    pub left: usize,
    pub top: usize,
    pub size: (u32, u32),
    pub colours: Colours,
}

/// Makes the picture as large as is asked for, or none where there is less than it should have.
pub fn unpack(from: &[u8], lies: &Lies, (width, height): (u32, u32)) -> Option<Vec<u8>> {
    let (width, height) = (width as usize, height as usize);
    let (wide, high) = (lies.size.0 as usize, lies.size.1 as usize);
    if lies.stride == 0 || width == 0 || height == 0 {
        return None;
    }
    // There are half as many rows of colours as of light, of the same length.
    let rows = from.len() * 2 / 3 / lies.stride;
    if lies.left + wide > lies.stride || lies.top + high > rows || wide * high == 0 {
        return None;
    }
    let (lights, tints) = from.split_at(rows * lies.stride);

    let (red, blue) = lies.colours.parts;
    let green = 1. - red - blue;
    let (dark, light, tint) = lies.colours.range();
    let dark = dark as i32;
    let light = fixed(1. / light);
    let (by_red, by_blue) = (2. * (1. - red) / tint, 2. * (1. - blue) / tint);
    let reds = fixed(by_red);
    let blues = fixed(by_blue);
    let greens = (fixed(-by_blue * blue / green), fixed(-by_red * red / green));
    let byte = |value: i32| ((value + 32_768) >> 16).clamp(0, 255) as u8;

    let mut points = Vec::with_capacity(width * height * 4);
    let is_whole = (width, height) == (wide, high);
    for y in 0..height {
        let (first, end) = part(y, height, high);
        let row = lies.top + (first + end) / 2;
        let tints = &tints[(row / 2).min((rows / 2).saturating_sub(1)) * lies.stride..];
        let upper = &lights[(lies.top + first) * lies.stride + lies.left..];
        for x in 0..width {
            let (value, column) = if is_whole {
                (i32::from(upper[x]), lies.left + x)
            } else {
                let (from, to) = part(x, width, wide);
                let sum: usize = (0..end - first)
                    .flat_map(|row| &upper[row * lies.stride..][from..to])
                    .map(|value| usize::from(*value))
                    .sum();
                let count = (end - first) * (to - from);
                ((sum / count) as i32, lies.left + (from + to) / 2)
            };
            let light = (value - dark) * light;
            let pair = &tints[column / 2 * 2..][..2];
            let (u, v) = (i32::from(pair[0]) - 128, i32::from(pair[1]) - 128);
            points.extend([
                byte(light + blues * u),
                byte(light + greens.0 * u + greens.1 * v),
                byte(light + reds * v),
                255,
            ]);
        }
    }
    Some(points)
}
/// Which of `all` stand for one of `count`: at least one.
fn part(at: usize, count: usize, all: usize) -> (usize, usize) {
    let from = at * all / count;
    (from, ((at + 1) * all / count).max(from + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (u32, u32) = (64, 36);
    const COLOURS: [[u8; 4]; 6] = [
        [0, 0, 0, 255],
        [255, 255, 255, 255],
        [200, 80, 40, 255],
        [0, 0, 255, 255],
        [0, 255, 0, 255],
        [90, 160, 230, 255],
    ];

    /// Fields of eight points each.
    fn picture((width, height): (u32, u32)) -> Vec<u8> {
        let field = |x: u32, y: u32| COLOURS[((x / 8 + y / 8) % 6) as usize];
        (0..height)
            .flat_map(|y| (0..width).flat_map(move |x| field(x, y)))
            .collect()
    }
    fn packed(points: &[u8], colours: Colours) -> Vec<u8> {
        let mut to = vec![0; points.len() / 4 * 3 / 2];
        pack(points, SIZE.0 as usize, colours, &mut to);
        to
    }

    #[test]
    fn a_picture_comes_back_as_it_was() {
        let points = picture(SIZE);
        for colours in [
            Colours::SMALL,
            Colours::LARGE,
            Colours::SMALL.full(true),
            Colours::LARGE.full(true),
        ] {
            let lies = Lies {
                stride: SIZE.0 as usize,
                left: 0,
                top: 0,
                size: SIZE,
                colours,
            };
            let back = unpack(&packed(&points, colours), &lies, SIZE).unwrap();
            let far = points
                .iter()
                .zip(&back)
                .map(|(one, two)| one.abs_diff(*two));
            assert!(far.max().unwrap() <= 3, "{colours:?}");
        }
    }

    /// The numbers that every table of these colours has.
    #[test]
    fn white_black_and_red_have_the_values_of_the_standard() {
        let red = [0, 0, 255, 255].repeat(64 * 36);
        let made = packed(&red, Colours::SMALL);
        assert_eq!((made[0], made[64 * 36], made[64 * 36 + 1]), (81, 90, 240));
        let made = packed(&red, Colours::LARGE);
        assert_eq!((made[0], made[64 * 36], made[64 * 36 + 1]), (63, 102, 240));
        for (value, light) in [(255, 235), (0, 16)] {
            let made = packed(&[value; 64 * 36 * 4], Colours::LARGE);
            assert_eq!(
                (made[0], made[64 * 36], made[64 * 36 + 1]),
                (light, 128, 128)
            );
        }
    }

    /// A decoder gives whole blocks, and says which part of them is seen.
    #[test]
    fn what_fills_the_blocks_is_not_seen() {
        let points = picture(SIZE);
        let small = packed(&points, Colours::SMALL);
        let (stride, rows, left, top) = (80, 48, 8, 4);
        let mut large = vec![7; stride * rows * 3 / 2];
        for (at, row) in small[..64 * 36].chunks(64).enumerate() {
            large[(top + at) * stride + left..][..64].copy_from_slice(row);
        }
        for (at, row) in small[64 * 36..].chunks(64).enumerate() {
            large[(rows + top / 2 + at) * stride + left..][..64].copy_from_slice(row);
        }
        let lies = Lies {
            stride,
            left,
            top,
            size: SIZE,
            colours: Colours::SMALL,
        };
        let back = unpack(&large, &lies, SIZE).unwrap();
        let far = points
            .iter()
            .zip(&back)
            .map(|(one, two)| one.abs_diff(*two));
        assert!(far.max().unwrap() <= 3);
        // Half as large, each point is what lay under it.
        let half = unpack(&large, &lies, (32, 18)).unwrap();
        assert_eq!(half.len(), 32 * 18 * 4);
        let at = |x: usize, y: usize| &half[(y * 32 + x) * 4..][..3];
        assert!(at(5, 1)[0] > 250 && at(1, 1)[0] < 5, "{:?}", at(5, 1));
        // What has too little for the picture is none.
        assert_eq!(unpack(&large[..large.len() / 2], &lies, SIZE), None);
    }
}
