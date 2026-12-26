//! What a person changes of their own preview: more light and a softer face. Nobody else sees it, so it is done where
//! the preview is drawn (`videoFilterOf` in `modules/meet/client/call/enhancement.ts`).

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Touch {
    #[default]
    Off,
    Subtle,
    Smooth,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Finish {
    pub light: bool,
    pub touch: Touch,
}

impl Finish {
    /// Draws on a picture of `width` points a row, with four bytes for each: blue, green, red and opacity.
    pub fn draw(self, points: &mut [u8], width: usize) {
        if self == Self::default() || width == 0 {
            return;
        }
        // The contrast, how strong the colours are, and how often it is softened. The page softens by 0.4 and 0.8 points
        // of the window, which are two dots each on most screens.
        let (contrast, colours, times) = match self.touch {
            Touch::Off => (1., 1., 0),
            Touch::Subtle => (0.97, 1.04, 1),
            Touch::Smooth => (0.95, 1.06, 5),
        };
        let more = |value: f32, by: f32| ((value - 0.5) * by + 0.5).clamp(0., 1.);
        let tones: [f32; 256] = std::array::from_fn(|value| {
            let value = value as f32 / 255.;
            let lit = if self.light {
                more((value * 1.16).min(1.), 1.06)
            } else {
                value
            };
            more(lit, contrast) * 255.
        });
        for point in points.as_chunks_mut::<4>().0 {
            let [blue, green, red] = [point[0], point[1], point[2]].map(|it| tones[it as usize]);
            let grey = 0.213 * red + 0.715 * green + 0.072 * blue;
            for (to, part) in point.iter_mut().zip([blue, green, red]) {
                *to = (grey + (part - grey) * colours + 0.5) as u8;
            }
        }
        let mut aside = Vec::new();
        for _ in 0..times {
            soften(points, width * 4, &mut aside);
        }
    }
}

/// Each point becomes the mean of itself and its neighbours: a quarter of both beside it and half of itself, first
/// across and then down.
fn soften(points: &mut [u8], stride: usize, aside: &mut Vec<u8>) {
    let mean = |one: u8, own: u8, two: u8| {
        ((u16::from(one) + 2 * u16::from(own) + u16::from(two) + 2) / 4) as u8
    };
    aside.clear();
    aside.extend_from_slice(points);
    for (to, from) in points
        .chunks_exact_mut(stride)
        .zip(aside.chunks_exact(stride))
    {
        if let Some(long) = stride.checked_sub(8) {
            let (left, own, right) = (&from[..long], &from[4..], &from[8..]);
            let around = left.iter().zip(own).zip(right);
            for (to, ((left, own), right)) in to[4..].iter_mut().zip(around) {
                *to = mean(*left, *own, *right);
            }
        }
    }
    aside.copy_from_slice(points);
    let Some(rows) = (points.len() / stride).checked_sub(2) else {
        return;
    };
    for row in 0..rows {
        let at = row * stride;
        let (above, own, below) = (
            &aside[at..],
            &aside[at + stride..],
            &aside[at + 2 * stride..],
        );
        let around = above.iter().zip(own).zip(below);
        for (to, ((above, own), below)) in points[at + stride..][..stride].iter_mut().zip(around) {
            *to = mean(*above, *own, *below);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(finish: Finish, point: [u8; 4]) -> [u8; 4] {
        let mut points = point.repeat(9);
        finish.draw(&mut points, 3);
        points[16..20].try_into().unwrap()
    }

    #[test]
    fn nothing_is_changed_unless_it_is_asked_for() {
        assert_eq!(
            drawn(Finish::default(), [10, 120, 240, 255]),
            [10, 120, 240, 255]
        );
    }

    #[test]
    fn more_light_brightens_the_middle_and_keeps_the_ends() {
        let light = Finish {
            light: true,
            touch: Touch::Off,
        };
        assert_eq!(drawn(light, [0, 0, 0, 255]), [0, 0, 0, 255]);
        assert_eq!(drawn(light, [255, 255, 255, 255]), [255, 255, 255, 255]);
        // 100 / 255 · 1.16, and 1.06 times as far from the middle.
        assert_eq!(drawn(light, [100, 100, 100, 255]), [115, 115, 115, 255]);
    }

    #[test]
    fn a_touch_up_softens_an_edge_and_no_flat_colour() {
        for touch in [Touch::Subtle, Touch::Smooth] {
            let finish = Finish {
                light: false,
                touch,
            };
            assert_eq!(drawn(finish, [128, 128, 128, 255]), [128, 128, 128, 255]);
            // A white row between grey ones.
            let mut points = [100_u8; 7 * 7 * 4];
            points[3 * 28..4 * 28].fill(200);
            finish.draw(&mut points, 7);
            let at = |row: usize| points[row * 28 + 12];
            assert!(
                at(3) < 180 && at(2) > 110 && at(2) == at(4),
                "{touch:?}: {} {}",
                at(2),
                at(3)
            );
        }
    }
}
