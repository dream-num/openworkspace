//! Puts something else behind a person. The rules are those of the page (`modules/meet/client/call/background.ts`).

use crate::picture::{Canvas, Picture, SEEN, Stretch, colour, plane, shrink};
use std::sync::Arc;

/// What stands behind a person.
#[derive(Clone, Debug)]
pub enum Behind {
    /// Their own room, a little out of focus.
    Soft,
    /// Their own room, so that nothing in it can be made out.
    Blur,
    /// From the lower left to the upper right. Each is red, green and blue.
    Colours([[u8; 3]; 3]),
    /// A picture that fills all of it, cut where it is too long or too high.
    Still(Arc<Picture>),
}
impl PartialEq for Behind {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Soft, Self::Soft) | (Self::Blur, Self::Blur) => true,
            (Self::Colours(one), Self::Colours(two)) => one == two,
            (Self::Still(one), Self::Still(two)) => Arc::ptr_eq(one, two),
            _ => false,
        }
    }
}

/// What is shown while it is not known where the person is.
const GROUND: [u8; 3] = [0x20, 0x21, 0x24];

/// Covers all of a picture, so that nothing of the room is seen.
pub fn ground(canvas: Canvas) {
    let ground = colour(GROUND.map(f32::from));
    for (plane, part) in canvas.into_iter().zip(ground) {
        plane.points.fill(part);
    }
}

#[derive(Default)]
pub struct Mixer {
    /// How surely each point shows the person, 256 by 144.
    mask: Vec<u8>,
    /// How surely each shows nothing of them.
    room: Vec<u8>,
    /// What stands behind, once for the size and the choice. For a blur it is small and made for every picture.
    behind: Picture,
    painted: Option<(Behind, (usize, usize))>,
    /// For each plane: the mask, the person and what stands behind.
    ways: [[Stretch; 3]; 3],
    rows: [Vec<u8>; 3],
    sums: Vec<u32>,
    blurred: Blurred,
}

impl Mixer {
    /// Takes what the network says. A narrow seam around the person keeps what is not sure behind them.
    pub fn mask(&mut self, sure: &[f32]) {
        let of = |value: f32| (value * 850.).clamp(0., 255.) as u8;
        self.mask.clear();
        self.mask.extend(sure.iter().map(|value| of(value - 0.45)));
        self.room.clear();
        self.room.extend(sure.iter().map(|value| of(0.45 - value)));
    }

    /// Draws the person before what they chose, over all of the canvas. Without a mask there is no person.
    pub fn draw(
        &mut self,
        picture: &Picture,
        behind: &Behind,
        canvas: Canvas,
        size: (usize, usize),
    ) {
        if self.mask.len() != SEEN.0 * SEEN.1 {
            return ground(canvas);
        }
        match behind {
            Behind::Soft => self.blur(picture, 96, 1.),
            Behind::Blur => self.blur(picture, 40, 1.5),
            _ => self.paint(behind, size),
        }
        for (index, to) in canvas.into_iter().enumerate() {
            let made = plane(size, index);
            let (person, person_size) = picture.points(index);
            let (behind, behind_size) = self.behind.points(index);
            let [masks, persons, behinds] = &mut self.ways[index];
            masks.begin(SEEN, made);
            persons.begin(person_size, made);
            behinds.begin(behind_size, made);
            let [sure, seen, back] = &mut self.rows;
            for row in [&mut *sure, seen, back] {
                row.resize(made.0, 0);
            }
            for (row, to) in to.points.chunks_mut(to.stride).enumerate().take(made.1) {
                masks.row(&self.mask, row, sure);
                persons.row(person, row, seen);
                behinds.row(behind, row, back);
                blend(&mut to[..made.0], seen, back, sure);
            }
        }
    }

    /// Fills the whole size, once for each choice.
    fn paint(&mut self, behind: &Behind, size: (usize, usize)) {
        if self
            .painted
            .as_ref()
            .is_some_and(|(it, had)| it == behind && *had == size)
        {
            return;
        }
        self.behind.resize(size);
        match behind {
            Behind::Still(still) => {
                let part = covering(still.size(), size);
                for (index, to) in self.behind.canvas().into_iter().enumerate() {
                    let half = usize::from(index > 0);
                    let ((left, top), (width, height)) = part;
                    let part = ((left >> half, top >> half), (width >> half, height >> half));
                    let ((points, (across, _)), made) = (still.points(index), plane(size, index));
                    if part.1.0 >= made.0 {
                        shrink(points, across, part, to.points, made, &mut self.sums);
                        continue;
                    }
                    let mut cut = vec![0; part.1.0 * part.1.1];
                    shrink(points, across, part, &mut cut, part.1, &mut self.sums);
                    let mut larger = Stretch::default();
                    larger.begin(part.1, made);
                    for (row, to) in to.points.chunks_exact_mut(made.0).enumerate() {
                        larger.row(&cut, row, to);
                    }
                }
            }
            Behind::Colours(colours) => gradient(colours, self.behind.canvas(), size),
            Behind::Soft | Behind::Blur => {}
        }
        self.painted = Some((behind.clone(), size));
    }

    /// Makes the room small, blurs it there, and leaves it to be drawn large again. The room is drawn a little larger
    /// than it is, so that its edge does not grow dark. The person is left out of it: their hair and their clothes would
    /// lie around them like a shadow.
    fn blur(&mut self, picture: &Picture, across: usize, by: f32) {
        const EDGE: usize = 4;
        self.painted = None;
        let size = picture.size();
        let high = (across * size.1)
            .div_ceil(size.0)
            .next_multiple_of(2)
            .max(2);
        self.behind.resize((across, high));
        for (index, to) in self.behind.canvas().into_iter().enumerate() {
            let (points, from) = picture.points(index);
            let made = plane((across, high), index);
            // One value of a colour is for two points, so its edge and its blur are half as wide.
            let edge = EDGE >> usize::from(index > 0);
            let by = if index > 0 { by / 2. } else { by };
            let larger = (made.0 + 2 * edge, made.1 + 2 * edge);
            let [small, room, _] = &mut self.rows;
            small.resize(larger.0 * larger.1, 0);
            shrink(
                points,
                from.0,
                ((0, 0), from),
                small,
                larger,
                &mut self.sums,
            );
            room.resize(small.len(), 0);
            shrink(
                &self.room,
                SEEN.0,
                ((0, 0), SEEN),
                room,
                larger,
                &mut self.sums,
            );
            soften(small, room, larger, by, &mut self.blurred);
            for (row, to) in to.points.chunks_exact_mut(made.0).enumerate() {
                let from = &small[(row + edge) * larger.0 + edge..][..made.0];
                to.copy_from_slice(from);
            }
        }
    }
}

/// `seen` where it is sure, and `back` where it is not.
fn blend(to: &mut [u8], seen: &[u8], back: &[u8], sure: &[u8]) {
    for (((to, seen), back), sure) in to.iter_mut().zip(seen).zip(back).zip(sure) {
        let sure = u16::from(*sure);
        let sum = u16::from(*seen) * sure + u16::from(*back) * (255 - sure) + 128;
        // Divides by 255, and rounds.
        *to = ((sum + (sum >> 8)) >> 8) as u8;
    }
}

/// The part in the middle of a picture that has the sides of `to`: where it begins, and how large it is.
fn covering(from: (usize, usize), to: (usize, usize)) -> ((usize, usize), (usize, usize)) {
    let wide = (from.1 * to.0 / to.1).clamp(2, from.0);
    let high = (from.0 * to.1 / to.0).clamp(2, from.1);
    let part = Picture::even((wide, high));
    let edge = Picture::even(((from.0 - part.0) / 2, (from.1 - part.1) / 2));
    (edge, part)
}

fn gradient(colours: &[[u8; 3]; 3], canvas: Canvas, size: (usize, usize)) {
    let (width, height) = (size.0 as f32, size.1 as f32);
    let long = width * width + height * height;
    // More steps than the eye can tell apart, so that the colour is worked out once for each of them.
    const STEPS: usize = 1024;
    let steps: Vec<_> = (0..=STEPS)
        .map(|step| {
            let place = step as f32 / STEPS as f32 * 2.;
            let first = (place as usize).min(1);
            let part = place - first as f32;
            let of = |at: usize| {
                let (from, to) = (
                    f32::from(colours[first][at]),
                    f32::from(colours[first + 1][at]),
                );
                from + (to - from) * part
            };
            colour([of(0), of(1), of(2)])
        })
        .collect();
    for (index, to) in canvas.into_iter().enumerate() {
        let made = plane(size, index);
        let points = (size.0 / made.0) as f32;
        for (row, to) in to.points.chunks_mut(to.stride).enumerate().take(made.1) {
            let up = height - (row as f32 + 0.5) * points;
            for (column, to) in to[..made.0].iter_mut().enumerate() {
                let along = (column as f32 + 0.5) * points;
                let place = (along * width + up * height) / long;
                *to = steps[(place * STEPS as f32) as usize][index];
            }
        }
    }
}

/// What a blur works with: how much each point counts, and what it is and counts after the rows.
#[derive(Default)]
struct Blurred {
    counts: Vec<f32>,
    rows: Vec<(f32, f32)>,
}

/// Blurs a small plane where it is, as a lens would. What shows nothing but the room counts, and the rest only where
/// there is nothing else near.
fn soften(
    points: &mut [u8],
    room: &[u8],
    (width, height): (usize, usize),
    by: f32,
    aside: &mut Blurred,
) {
    let far = (by * 3.).ceil() as isize;
    let weights: Vec<_> = (-far..=far)
        .map(|away| (away, (-((away * away) as f32) / (2. * by * by)).exp()))
        .collect();
    let near = |at: usize, away: isize, long: usize| at.saturating_add_signed(away).min(long - 1);
    let Blurred { counts, rows } = aside;
    counts.clear();
    counts.extend(
        room.iter()
            .map(|room| ((f32::from(*room) - 230.) / 25.).max(0.001)),
    );
    rows.clear();
    for (row, counts) in points.chunks_exact(width).zip(counts.chunks_exact(width)) {
        rows.extend((0..width).map(|column| {
            weights.iter().fold((0., 0.), |sum, (away, weight)| {
                let at = near(column, *away, width);
                let count = counts[at] * weight;
                (sum.0 + f32::from(row[at]) * count, sum.1 + count)
            })
        }));
    }
    for row in 0..height {
        for column in 0..width {
            let sum = weights.iter().fold((0., 0.), |sum, (away, weight)| {
                let (point, count) = rows[near(row, *away, height) * width + column];
                (sum.0 + point * weight, sum.1 + count * weight)
            });
            points[row * width + column] = (sum.0 / sum.1 + 0.5) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (usize, usize) = (640, 360);

    fn plain(colour: [u8; 3]) -> Picture {
        Picture::of(SIZE.0, SIZE.1, &colour.repeat(SIZE.0 * SIZE.1)).unwrap()
    }
    fn drawn(
        mixer: &mut Mixer,
        picture: &Picture,
        behind: &Behind,
        size: (usize, usize),
    ) -> Picture {
        let mut made = Picture::default();
        made.resize(size);
        mixer.draw(picture, behind, made.canvas(), size);
        made
    }
    /// The left half is a person.
    fn left() -> Vec<f32> {
        (0..SEEN.0 * SEEN.1)
            .map(|at| f32::from(u8::from(at % SEEN.0 < SEEN.0 / 2)))
            .collect()
    }
    fn at(picture: &Picture, x: usize, y: usize) -> [u8; 3] {
        let half = picture.size().0 / 2;
        [
            picture.points(0).0[y * picture.size().0 + x],
            picture.points(1).0[y / 2 * half + x / 2],
            picture.points(2).0[y / 2 * half + x / 2],
        ]
    }

    #[test]
    fn a_person_stands_before_what_they_chose() {
        let (room, wall) = ([200, 30, 30], [20, 40, 220]);
        let mut mixer = Mixer::default();
        mixer.mask(&left());
        let still = Behind::Still(Arc::new(plain(wall)));
        for size in [SIZE, (320, 180)] {
            let made = drawn(&mut mixer, &plain(room), &still, size);
            let right = size.0 - 10;
            assert_eq!(at(&made, 10, 50), colour(room.map(f32::from)));
            assert_eq!(at(&made, right, 50), colour(wall.map(f32::from)));
        }
    }

    #[test]
    fn without_a_mask_nothing_of_the_room_is_seen() {
        let mut mixer = Mixer::default();
        let made = drawn(&mut mixer, &plain([250, 250, 250]), &Behind::Blur, SIZE);
        let mut dark = Picture::default();
        dark.resize(SIZE);
        ground(dark.canvas());
        assert_eq!(made, dark);
        assert_eq!(at(&dark, 0, 0), colour(GROUND.map(f32::from)));
    }

    #[test]
    fn what_is_not_sure_stays_behind_the_person() {
        let mut mixer = Mixer::default();
        mixer.mask(&[0., 0.45, 0.6, 0.76, 1.]);
        assert_eq!(mixer.mask, [0, 0, 127, 255, 255]);
    }

    #[test]
    fn colours_go_from_the_lower_left_to_the_upper_right() {
        let mut mixer = Mixer::default();
        mixer.mask(&vec![0.; SEEN.0 * SEEN.1]);
        let sky = [[0xb1, 0xf0, 0xef], [0x69, 0x9c, 0xc8], [0x20, 0x3d, 0x7a]];
        let made = drawn(&mut mixer, &plain([0; 3]), &Behind::Colours(sky), SIZE);
        for ((x, y), of) in [((0, 359), 0), ((320, 180), 1), ((639, 0), 2)] {
            let (seen, meant) = (at(&made, x, y), colour(sky[of].map(f32::from)));
            for (seen, meant) in seen.iter().zip(meant) {
                assert!(seen.abs_diff(meant) < 3, "{x} {y}: {seen} and not {meant}");
            }
        }
    }

    #[test]
    fn a_still_is_cut_and_not_pressed() {
        assert_eq!(covering((1000, 500), (640, 360)), ((56, 0), (888, 500)));
        assert_eq!(covering((500, 1000), (640, 360)), ((0, 360), (500, 280)));
        assert_eq!(covering((1280, 720), (1280, 720)), ((0, 0), (1280, 720)));
        assert_eq!(covering((2, 2), (1280, 720)), ((0, 0), (2, 2)));
    }

    #[test]
    fn a_blurred_room_cannot_be_read() {
        // Bars of four points from black to white, as writing on a board. The slight blur leaves a trace of them.
        let bars = (0..SIZE.0 * SIZE.1).flat_map(|at| [if at / 4 % 2 == 0 { 255 } else { 0 }; 3]);
        let room = Picture::of(SIZE.0, SIZE.1, &bars.collect::<Vec<u8>>()).unwrap();
        let mut mixer = Mixer::default();
        mixer.mask(&vec![0.; SEEN.0 * SEEN.1]);
        for (behind, most_left) in [(Behind::Soft, 40), (Behind::Blur, 12)] {
            let made = drawn(&mut mixer, &room, &behind, SIZE);
            let row = &made.points(0).0[100 * SIZE.0..][..SIZE.0];
            let (least, most) = (row.iter().min().unwrap(), row.iter().max().unwrap());
            assert!(most - least < most_left, "{behind:?}: {least} to {most}");
        }
    }

    #[test]
    fn a_person_casts_no_shadow_on_a_blurred_room() {
        let (person, room) = ([200, 30, 30], [20, 40, 220]);
        let row = |_| [person.repeat(SIZE.0 / 2), room.repeat(SIZE.0 / 2)].concat();
        let points: Vec<u8> = (0..SIZE.1).flat_map(row).collect();
        let picture = Picture::of(SIZE.0, SIZE.1, &points).unwrap();
        let mut mixer = Mixer::default();
        mixer.mask(&left());
        for behind in [Behind::Soft, Behind::Blur] {
            let made = drawn(&mut mixer, &picture, &behind, SIZE);
            // The mask is made larger, so its edge is a few points wide.
            for x in [326, 340, 400, 639] {
                let (seen, meant) = (at(&made, x, 180), colour(room.map(f32::from)));
                for (seen, meant) in seen.iter().zip(meant) {
                    assert!(seen.abs_diff(meant) < 3, "{behind:?} {x}: {seen}, {meant}");
                }
            }
        }
    }

    #[test]
    fn a_still_is_painted_once() {
        let mut mixer = Mixer::default();
        mixer.mask(&left());
        let still = Arc::new(plain([90; 3]));
        let behind = Behind::Still(still.clone());
        drawn(&mut mixer, &plain([0; 3]), &behind, SIZE);
        mixer.behind.canvas()[0].points[0] = 7;
        drawn(&mut mixer, &plain([0; 3]), &behind, SIZE);
        assert_eq!(mixer.behind.points(0).0[0], 7, "it was painted again");
        drawn(
            &mut mixer,
            &plain([0; 3]),
            &Behind::Still(Arc::new((*still).clone())),
            SIZE,
        );
        assert_ne!(
            mixer.behind.points(0).0[0],
            7,
            "another picture was not painted"
        );
    }
}
