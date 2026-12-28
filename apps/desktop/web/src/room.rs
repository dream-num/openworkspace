//! What stands over a page, as rectangles.
//!
//! On Windows a web view is a window of its own in front of everything that GPUI draws, and not beneath it as on a Mac.
//! That window leaves these rectangles out. A menu, a dialog or a toast of the client is seen there and pressed there,
//! and the page goes on beside it.

use gpui::{Bounds, Pixels, Point, point, px};

/// How far apart the places lie that are looked at. Nothing that opens over a page is smaller.
const STEP: (f32, f32) = (24., 16.);
/// How close an edge is found.
const CLOSE: f32 = 0.25;
/// More of them would be something else than what a person opened.
const MOST: usize = 16;

/// The rectangles of `page` that are not free. `is_free` says of a place whether the page is the first thing there.
pub(crate) fn taken(
    page: Bounds<Pixels>,
    is_free: impl Fn(Point<Pixels>) -> bool,
) -> Vec<Bounds<Pixels>> {
    let mut found: Vec<Bounds<Pixels>> = vec![];
    for y in places(page.top(), page.bottom(), STEP.1) {
        for x in places(page.left(), page.right(), STEP.0) {
            let at = point(x, y);
            if found.iter().any(|one| one.contains(&at)) || is_free(at) {
                continue;
            }
            found.push(around(at, page, &is_free));
            if found.len() == MOST {
                return found;
            }
        }
    }
    found
}

/// From half a step within one edge to the other.
fn places(from: Pixels, to: Pixels, step: f32) -> impl Iterator<Item = Pixels> {
    let (from, to) = (f32::from(from), f32::from(to));
    let many = ((to - from) / step).ceil().max(0.) as usize;
    (0..many)
        .map(move |at| from + (at as f32 + 0.5) * step)
        .filter(move |at| *at < to)
        .map(px)
}

/// The largest rectangle around a place that is taken. Two menus side by side are not one: the sides are looked for at
/// both ends of it and in between.
fn around(
    at: Point<Pixels>,
    page: Bounds<Pixels>,
    is_free: &impl Fn(Point<Pixels>) -> bool,
) -> Bounds<Pixels> {
    let row = |x| is_free(point(x, at.y));
    let (left, right) = (edge(at.x, page.left(), row), edge(at.x, page.right(), row));
    let columns = [left + px(1.), at.x, right - px(1.)];
    let ends = |to: Pixels| {
        columns.map(|x| {
            // An end that is not taken at this row at all is a round corner.
            match is_free(point(x, at.y)) {
                true => to,
                false => edge(at.y, to, |y| is_free(point(x, y))),
            }
        })
    };
    let top = ends(page.top()).into_iter().fold(page.top(), Pixels::max);
    let bottom = ends(page.bottom())
        .into_iter()
        .fold(page.bottom(), Pixels::min);
    Bounds::from_corners(point(left, top), point(right, bottom))
}

/// Where it becomes free on the way from a place that is taken, or the end of the way.
fn edge(from: Pixels, to: Pixels, is_free: impl Fn(Pixels) -> bool) -> Pixels {
    let (mut taken, end) = (f32::from(from), f32::from(to));
    let step = if end > taken { STEP.1 } else { -STEP.1 };
    let mut free = loop {
        let next = taken + step;
        if (end - next) * step <= 0. {
            // The last place before the end says whether it is taken up to there.
            let last = end - step.signum() * CLOSE;
            if !is_free(px(last)) {
                return to;
            }
            break last;
        }
        if is_free(px(next)) {
            break next;
        }
        taken = next;
    };
    while (free - taken).abs() > CLOSE {
        let middle = (free + taken) / 2.;
        if is_free(px(middle)) {
            free = middle;
        } else {
            taken = middle;
        }
    }
    px(free)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn rect(left: f32, top: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(left), px(top)), size(px(width), px(height)))
    }
    fn found(over: &[Bounds<Pixels>]) -> Vec<Bounds<Pixels>> {
        let page = rect(300., 40., 900., 700.);
        taken(page, |at| {
            page.contains(&at) && !over.iter().any(|one| one.contains(&at))
        })
    }
    /// As close as an edge is found.
    fn assert_like(found: Bounds<Pixels>, wanted: Bounds<Pixels>) {
        let ends = |one: Bounds<Pixels>| [one.left(), one.top(), one.right(), one.bottom()];
        for (one, other) in ends(found).into_iter().zip(ends(wanted)) {
            assert!((one - other).abs() <= px(0.5), "{found:?} for {wanted:?}");
        }
    }

    #[test]
    fn a_page_alone_leaves_nothing_out() {
        assert!(found(&[]).is_empty());
        // The strip by which the width is changed reaches a little into the page.
        assert!(found(&[rect(292., 40., 12., 700.)]).is_empty());
    }

    #[test]
    fn a_menu_is_found_to_its_edges() {
        let menu = rect(412.5, 96., 221., 318.);
        let found = found(&[menu]);
        assert_eq!(found.len(), 1);
        assert_like(found[0], menu);
    }

    #[test]
    fn what_reaches_over_the_page_ends_with_it() {
        let menu = rect(200., 10., 240., 300.);
        let found = found(&[menu]);
        assert_eq!(found.len(), 1);
        assert_like(found[0], rect(300., 40., 140., 270.));
    }

    #[test]
    fn a_menu_beside_a_menu_stays_apart_from_it() {
        let (menu, beside) = (rect(400., 60., 200., 400.), rect(600., 200., 180., 120.));
        let found = found(&[menu, beside]);
        let is_over = |at: Point<Pixels>| found.iter().any(|one| one.contains(&at));
        for (x, y, over) in [
            (420., 70., true),
            (590., 450., true),
            (700., 260., true),
            // Beside the first and over the second, where one rectangle around both would lie.
            (700., 80., false),
            (700., 440., false),
        ] {
            assert_eq!(is_over(point(px(x), px(y))), over, "{x}, {y}: {found:?}");
        }
    }

    #[test]
    fn a_dialog_takes_all_of_it() {
        let found = found(&[rect(0., 0., 1400., 900.)]);
        assert_eq!(found.len(), 1);
        assert_like(found[0], rect(300., 40., 900., 700.));
    }
}
