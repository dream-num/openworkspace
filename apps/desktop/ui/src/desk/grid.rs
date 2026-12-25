//! Where the widgets of a desk stand. What is kept is only an order: each widget takes the first free place that fits,
//! so that one list fills six columns and four, and no kept coordinate can become wrong. The page's side is
//! `modules/workbench/client/desk/layout.ts`.

use super::{Frame, Size, Widget};

/// A widget on a desk, by its id, and its size.
pub type Put = (String, Size);

/// The places of a desk as wide as its page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub columns: usize,
    /// How wide one place is, how high, and how far from the next.
    pub cell: f32,
    pub row: f32,
    pub gap: f32,
    pub compact: bool,
}
/// Where one stands, in places.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Grid {
    /// Six columns, four where the page is narrow, and small square places where it is very narrow.
    pub fn of(width: f32) -> Self {
        let columns = if width >= 940. { 6 } else { 4 };
        let compact = width < 560.;
        let gap = if compact { 10. } else { 14. };
        let cell = (width - gap * (columns as f32 - 1.)) / columns as f32;
        Self {
            columns,
            cell,
            row: if compact { cell } else { 92. },
            gap,
            compact,
        }
    }
    /// From the desk's corner to the spot's, and how large that is.
    pub fn bounds(&self, spot: Spot) -> [f32; 4] {
        let (across, down) = (self.cell + self.gap, self.row + self.gap);
        [
            spot.x as f32 * across,
            spot.y as f32 * down,
            spot.w as f32 * across - self.gap,
            spot.h as f32 * down - self.gap,
        ]
    }
    pub fn high(&self, rows: usize) -> f32 {
        (rows as f32 * (self.row + self.gap) - self.gap).max(0.)
    }
    pub fn frame(&self, widget: &Widget, size: Size, sample: bool) -> Frame {
        let (w, h) = size.span(self.columns);
        let [_, _, width, height] = self.bounds(Spot { x: 0, y: 0, w, h });
        Frame {
            size,
            columns: self.columns,
            compact: self.compact,
            sample,
            width,
            height,
            color: widget.color(),
        }
    }
}
impl Size {
    /// Columns and rows. The largest turns upright where there are only four columns.
    pub fn span(self, columns: usize) -> (usize, usize) {
        match self {
            Self::Icon => (1, 1),
            Self::Small => (2, 2),
            Self::Medium => (4, 2),
            Self::Large => (4, 4),
            Self::Xlarge if columns == 4 => (4, 6),
            Self::Xlarge => (6, 4),
        }
    }
    /// The text id of its name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Icon => "icon",
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::Xlarge => "xlarge",
        }
    }
}

/// The spot of each size in the order they come, and how many rows there are.
pub fn place(sizes: impl IntoIterator<Item = Size>, columns: usize) -> (Vec<Spot>, usize) {
    let mut taken: Vec<Vec<bool>> = vec![];
    let mut spots = vec![];
    for size in sizes {
        let (w, h) = size.span(columns);
        let free = |taken: &[Vec<bool>], x: usize, y: usize| {
            (y..y + h).all(|row| (taken.get(row)).is_none_or(|row| !row[x..x + w].contains(&true)))
        };
        let (mut x, mut y) = (0, 0);
        while !free(&taken, x, y) {
            x += 1;
            if x > columns - w {
                (x, y) = (0, y + 1);
            }
        }
        if taken.len() < y + h {
            taken.resize_with(y + h, || vec![false; columns]);
        }
        for row in &mut taken[y..y + h] {
            row[x..x + w].fill(true);
        }
        spots.push(Spot { x, y, w, h });
    }
    let rows = taken.len();
    (spots, rows)
}
pub fn place_all(widgets: &[Put], columns: usize) -> (Vec<Spot>, usize) {
    place(widgets.iter().map(|(_, size)| *size), columns)
}

pub fn moved(widgets: &[Put], id: &str, to: usize) -> Vec<Put> {
    let mut rest = widgets.to_vec();
    let Some(at) = rest.iter().position(|(one, _)| one == id) else {
        return rest;
    };
    let one = rest.remove(at);
    rest.insert(to.min(rest.len()), one);
    rest
}
pub fn resized(widgets: &[Put], id: &str, size: Size) -> Vec<Put> {
    let to = |(one, kept): &Put| (one.clone(), if one == id { size } else { *kept });
    widgets.iter().map(to).collect()
}
/// The order in which a widget that is held at this place, in places of the grid, would stand closest to it. The order
/// there is wins over one that is only a little closer, so that the desk does not flicker between two while the pointer
/// rests.
pub fn order_at(widgets: &[Put], id: &str, x: f32, y: f32, columns: usize) -> Vec<Put> {
    let far = |order: &[Put]| {
        let at = order.iter().position(|(one, _)| one == id);
        at.map_or(f32::INFINITY, |at| {
            let spot = place_all(order, columns).0[at];
            (spot.x as f32 - x).hypot(spot.y as f32 - y)
        })
    };
    let (mut best, mut least) = (widgets.to_vec(), far(widgets) - 0.25);
    for at in 0..widgets.len() {
        let order = moved(widgets, id, at);
        let far = far(&order);
        if far < least {
            (best, least) = (order, far);
        }
    }
    best
}
/// The size of those there are that is closest to a width and a height in places.
pub fn size_at(sizes: &[Size], w: f32, h: f32, columns: usize) -> Option<Size> {
    let far = |size: Size| {
        let (across, down) = size.span(columns);
        (across as f32 - w).abs() + (down as f32 - h).abs()
    };
    // The first of two that are as close.
    let mut best = None;
    for size in sizes {
        if best.is_none_or(|(_, least)| far(*size) < least) {
            best = Some((*size, far(*size)));
        }
    }
    best.map(|(size, _)| size)
}
/// The whole order after the ones that are shown have changed: those of an app that is off keep their places.
pub fn with_hidden(all: &[Put], shown: Vec<Put>, is_shown: impl Fn(&str) -> bool) -> Vec<Put> {
    let mut next = shown.into_iter();
    let mut merged = vec![];
    for one in all {
        if is_shown(&one.0) {
            merged.extend(next.next());
        } else {
            merged.push(one.clone());
        }
    }
    merged.extend(next);
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use Size::{Icon, Large, Medium, Small, Xlarge};

    const SIZES: [Size; 5] = [Icon, Small, Medium, Large, Xlarge];
    fn desk(widgets: &[(&str, Size)]) -> Vec<Put> {
        (widgets.iter().map(|(id, size)| ((*id).to_owned(), *size))).collect()
    }
    fn ids(widgets: &[Put]) -> String {
        widgets.iter().map(|(id, _)| id.as_str()).collect()
    }
    fn at(widgets: &[Put], columns: usize) -> Vec<(usize, usize)> {
        let (spots, _) = place_all(widgets, columns);
        spots.iter().map(|spot| (spot.x, spot.y)).collect()
    }

    #[test]
    fn each_widget_takes_the_first_free_place_that_fits() {
        let desk = desk(&[
            ("a", Medium),
            ("b", Small),
            ("c", Icon),
            ("d", Large),
            ("e", Icon),
        ]);
        assert_eq!(at(&desk, 6), [(0, 0), (4, 0), (0, 2), (1, 2), (5, 2)]);
        assert_eq!(at(&desk, 4), [(0, 0), (0, 2), (2, 2), (0, 4), (3, 2)]);
        assert_eq!(place_all(&desk, 6).1, 6);
        assert_eq!(place_all(&[], 6).1, 0);
    }
    #[test]
    fn no_two_overlap_and_none_leaves_the_grid() {
        for columns in [4, 6] {
            for seed in 0..60 {
                let sizes = (0..=seed % 12).map(|at| SIZES[(seed * 7 + at * at * 3 + at) % 5]);
                let (spots, rows) = place(sizes, columns);
                let mut taken = std::collections::HashSet::new();
                for spot in spots {
                    assert!(spot.x + spot.w <= columns && spot.y + spot.h <= rows);
                    for cell in 0..spot.w * spot.h {
                        let cell = (spot.x + cell % spot.w, spot.y + cell / spot.w);
                        assert!(
                            taken.insert(cell),
                            "{columns} columns, seed {seed}: {cell:?}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn a_held_one_goes_where_it_stands_closest_and_stays_while_the_pointer_rests() {
        let desk = desk(&[("a", Small), ("b", Small), ("c", Small)]);
        assert_eq!(ids(&order_at(&desk, "a", 4., 0., 6)), "bca");
        assert_eq!(ids(&order_at(&desk, "c", 0., 0., 6)), "cab");
        assert_eq!(ids(&order_at(&desk, "a", 1., 0., 6)), "abc");
        assert_eq!(ids(&order_at(&desk, "b", 2.1, 0.3, 6)), "abc");
        assert_eq!(ids(&order_at(&[], "a", 0., 0., 6)), "");
    }
    #[test]
    fn a_corner_snaps_to_the_closest_size_there_is() {
        assert_eq!(size_at(&[Small, Medium], 5.6, 4., 6), Some(Medium));
        assert_eq!(size_at(&[Icon, Small, Medium], 1.2, 1.1, 6), Some(Icon));
        assert_eq!(size_at(&[Large, Xlarge], 4., 5.6, 4), Some(Xlarge));
        assert_eq!(size_at(&[Small], 6., 6., 6), Some(Small));
    }
    #[test]
    fn moving_and_sizing_leave_the_others_as_they_are() {
        let desk = desk(&[("a", Small), ("b", Medium), ("c", Icon)]);
        assert_eq!(ids(&moved(&desk, "a", 99)), "bca");
        assert_eq!(ids(&moved(&desk, "c", 0)), "cab");
        assert_eq!(moved(&desk, "x", 0), desk);
        let sizes: Vec<_> = resized(&desk, "b", Small)
            .iter()
            .map(|(_, size)| *size)
            .collect();
        assert_eq!(sizes, [Small, Small, Icon]);
    }
    #[test]
    fn those_of_an_app_that_is_off_keep_their_places() {
        let all = desk(&[("a", Small), ("x", Small), ("b", Small), ("y", Small)]);
        let is_shown = |id: &str| !["x", "y"].contains(&id);
        let shown = desk(&[("b", Small), ("a", Small)]);
        assert_eq!(ids(&with_hidden(&all, shown.clone(), is_shown)), "bxay");
        assert_eq!(
            ids(&with_hidden(&all, desk(&[("b", Small)]), is_shown)),
            "bxy"
        );
        let more = desk(&[("a", Small), ("b", Small), ("c", Icon)]);
        assert_eq!(ids(&with_hidden(&all, more, is_shown)), "axbyc");
    }
}
