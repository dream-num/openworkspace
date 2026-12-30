//! Pictures made to fit: the size a film of them has, and each of them brought to it.

use ows_ui::capture::Picture;

/// The largest size of these proportions within `most`, or the picture's own. Both sides are even, as the encoders want
/// them.
pub fn within((width, height): (u32, u32), most: (u32, u32)) -> (u32, u32) {
    let share = (f64::from(most.0) / f64::from(width.max(1)))
        .min(f64::from(most.1) / f64::from(height.max(1)))
        .min(1.);
    let side = |side: u32| ((f64::from(side) * share).round() as u32 & !1).max(2);
    (side(width), side(height))
}

/// All of a picture in one of this size, in its middle and black around it: a window that is recorded may be made
/// larger, and the film keeps its size.
pub fn fitted(picture: &Picture, (width, height): (u32, u32)) -> Picture {
    if (picture.width, picture.height) == (width, height) {
        return picture.clone();
    }
    let (across, down) = (picture.width.max(1), picture.height.max(1));
    let share = (width as f32 / across as f32).min(height as f32 / down as f32);
    let (inner, high) = (
        ((across as f32 * share) as u32).clamp(1, width),
        ((down as f32 * share) as u32).clamp(1, height),
    );
    let (left, top) = ((width - inner) / 2, (height - high) / 2);
    let mut points = [0, 0, 0, 255].repeat((width * height) as usize);
    // For each column, the two it lies between and how far it is to the second, in parts of 256.
    let between = |at: u32, share: f32, most: u32| {
        let place = ((at as f32 + 0.5) / share - 0.5).max(0.);
        let first = (place as u32).min(most - 1);
        let second = (first + 1).min(most - 1);
        (
            first as usize,
            second as usize,
            (place.fract() * 256.) as u32,
        )
    };
    let columns: Vec<_> = (0..inner).map(|x| between(x, share, across)).collect();
    for y in 0..high {
        let (one, two, low) = between(y, share, down);
        let row = |at: usize| &picture.points[at * across as usize * 4..][..across as usize * 4];
        let (one, two) = (row(one), row(two));
        let to = (((top + y) * width + left) * 4) as usize;
        let to = points[to..to + inner as usize * 4].as_chunks_mut::<4>().0;
        for (to, (left, right, part)) in to.iter_mut().zip(&columns) {
            for colour in 0..3 {
                let mixed = |row: &[u8]| {
                    let (left, right) = (row[left * 4 + colour], row[right * 4 + colour]);
                    u32::from(left) * (256 - part) + u32::from(right) * part
                };
                to[colour] = ((mixed(one) * (256 - low) + mixed(two) * low) >> 16) as u8;
            }
        }
    }
    Picture::new(width, height, points)
}

/// A picture turned a quarter to the right.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn turned(picture: &Picture) -> Picture {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let mut points = Vec::with_capacity(picture.points.len());
    for x in 0..width {
        for y in (0..height).rev() {
            let at = (y * width + x) * 4;
            points.extend_from_slice(&picture.points[at..at + 4]);
        }
    }
    Picture::new(picture.height, picture.width, points)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_is_at_most_as_large_as_the_page_s() {
        let most = (1920, 1080);
        assert_eq!(within((1280, 720), most), (1280, 720));
        assert_eq!(within((3024, 1964), most), (1662, 1080));
        assert_eq!(within((5120, 1440), most), (1920, 540));
        assert_eq!(within((801, 601), most), (800, 600));
        assert_eq!(within((3, 9000), most), (2, 1080));
    }

    #[test]
    fn a_picture_of_other_proportions_stands_in_the_middle() {
        let red = Picture::new(4, 4, [0, 0, 255, 255].repeat(16));
        let wide = fitted(&red, (16, 8));
        let at = |x: usize, y: usize| wide.points[(y * 16 + x) * 4..][..4].to_vec();
        assert_eq!(at(3, 4), [0, 0, 0, 255]);
        assert_eq!(at(4, 0), [0, 0, 255, 255]);
        assert_eq!(at(11, 7), [0, 0, 255, 255]);
        assert_eq!(at(12, 4), [0, 0, 0, 255]);
        assert!(std::sync::Arc::ptr_eq(
            &red.points,
            &fitted(&red, (4, 4)).points
        ));
    }

    #[test]
    fn a_turned_picture_has_its_left_edge_above() {
        let point = |at: u8| [at, at, at, 255];
        // One row of two points: after a quarter to the right the first is above the second.
        let row = Picture::new(2, 1, [point(1), point(2)].concat());
        let turned = turned(&row);
        assert_eq!((turned.width, turned.height), (1, 2));
        assert_eq!(*turned.points, [point(1), point(2)].concat());
        // Two rows of one: the lower one comes first.
        let column = Picture::new(1, 2, [point(1), point(2)].concat());
        assert_eq!(
            *super::turned(&column).points,
            [point(2), point(1)].concat()
        );
    }
}
