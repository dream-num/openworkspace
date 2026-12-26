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
/// Where one step of a menu or of a key takes a widget: its place in the order, and whether that is beside where it is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Step {
    pub to: usize,
    pub beside: bool,
}
/// The next place before or after where a widget is. A smaller one can fill the same gap before or after a larger one:
/// steps that nobody would see are passed over.
pub fn step(widgets: &[Put], id: &str, columns: usize, later: bool) -> Option<Step> {
    let at = widgets.iter().position(|(one, _)| one == id)?;
    let from = place_all(widgets, columns).0[at];
    let seen = |to: usize| {
        let spot = place_all(&moved(widgets, id, to), columns).0[to];
        ((spot.x, spot.y) != (from.x, from.y)).then_some(Step {
            to,
            beside: spot.y == from.y,
        })
    };
    if later {
        (at + 1..widgets.len()).find_map(seen)
    } else {
        (0..at).rev().find_map(seen)
    }
}
/// On four columns a small card that is moved across a wide one can fill an earlier gap again and miss the row it was
/// meant for. The wide one is moved across the small one instead, and across its neighbor in the row, where the two rows
/// change places and everything else stays.
fn across_wide(
    widgets: &[Put],
    columns: usize,
    spots: &[Spot],
    from: Spot,
    y: f32,
) -> Option<(Vec<Put>, usize)> {
    let is_small = |spot: &Spot| (spot.y, spot.w, spot.h) == (from.y, from.w, from.h);
    let up = y < from.y as f32;
    let wide = spots.iter().position(|spot| {
        let touches = if up {
            spot.y + spot.h == from.y
        } else {
            from.y + from.h == spot.y
        };
        spot.w == columns && touches
    })?;
    let beside = spots[wide];
    let row = if up { beside.y } else { from.y + beside.h };
    if (row as f32 - y).abs() >= beside.h as f32 / 2. {
        return None;
    }
    let wide_row = if up { beside.y + from.h } else { from.y };
    let small = spots.iter().position(is_small)?;
    let order = moved(widgets, &widgets[wide].0, small);
    let (next, _) = place_all(&order, columns);
    let stays = widgets.iter().enumerate().all(|(at, (id, _))| {
        let before = spots[at];
        let expected = if at == wide {
            wide_row
        } else if is_small(&before) {
            row
        } else {
            before.y
        };
        let after = order.iter().position(|(one, _)| one == id);
        after.is_some_and(|after| (next[after].x, next[after].y) == (before.x, expected))
    });
    stays.then_some((order, row))
}
/// The order in which a widget that is held at this place, in places of the grid, would stand closest to it. The order
/// there is wins over one that is only a little closer, so that the desk does not flicker between two while the pointer
/// rests.
pub fn order_at(widgets: &[Put], id: &str, x: f32, y: f32, columns: usize) -> Vec<Put> {
    let spots = place_all(widgets, columns).0;
    let Some(held) = widgets.iter().position(|(one, _)| one == id) else {
        return widgets.to_vec();
    };
    let from = spots[held];
    let far = |spot: Spot| (spot.x as f32 - x).hypot(spot.y as f32 - y);
    let (mut best, mut least) = (widgets.to_vec(), far(from) - 0.25);
    for at in 0..widgets.len() {
        let order = moved(widgets, id, at);
        let far = far(place_all(&order, columns).0[at]);
        if far < least {
            (best, least) = (order, far);
        }
    }
    if from.w * 2 == columns && (y - from.y as f32).abs() > from.h as f32 / 2. {
        let swapped = across_wide(widgets, columns, &spots, from, y);
        if let Some((order, row)) = swapped
            && (from.x as f32 - x).hypot(row as f32 - y) < least
        {
            return order;
        }
    }
    best
}
/// The whole order after those that are seen have changed places. What has nothing to show, and those of an app that is
/// off, keep theirs.
pub fn reordered(all: &[Put], order: &[Put]) -> Vec<Put> {
    let mut next = order.iter();
    let seen = |id: &str| order.iter().any(|(one, _)| one == id);
    let put = |one: &Put| {
        if seen(&one.0) {
            next.next().unwrap_or(one)
        } else {
            one
        }
        .clone()
    };
    all.iter().map(put).collect()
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
    fn a_step_passes_over_places_that_look_the_same() {
        let desk = desk(&[("a", Medium), ("b", Small), ("c", Medium)]);
        let to = |to, beside| Some(Step { to, beside });
        assert_eq!(step(&desk, "c", 6, false), to(0, false));
        assert_eq!(step(&desk, "b", 6, false), to(0, true));
        assert_eq!(step(&desk, "b", 6, true), None);
        assert_eq!(step(&desk, "c", 4, false), to(1, false));
        assert_eq!(step(&desk, "b", 4, true), to(2, false));
        assert_eq!(step(&desk, "x", 6, true), None);
    }
    #[test]
    fn each_step_goes_where_its_arrow_points() {
        for columns in [4, 6] {
            for at in 0..125 {
                let sizes = [SIZES[at % 5], SIZES[at / 5 % 5], SIZES[at / 25]];
                let desk = desk(&[("a", sizes[0]), ("b", sizes[1]), ("c", sizes[2])]);
                let spots = place_all(&desk, columns).0;
                for (index, id) in ["a", "b", "c"].into_iter().enumerate() {
                    for later in [false, true] {
                        let Some(step) = step(&desk, id, columns, later) else {
                            continue;
                        };
                        let (from, to) = (
                            spots[index],
                            place_all(&moved(&desk, id, step.to), columns).0[step.to],
                        );
                        assert_eq!(step.beside, from.y == to.y);
                        let after = if step.beside {
                            to.x > from.x
                        } else {
                            to.y > from.y
                        };
                        assert_eq!(after, later, "{columns} {sizes:?} {id}");
                    }
                }
            }
        }
    }
    /// Where each stands, by its name, on four columns.
    fn on_four(widgets: &[Put]) -> Vec<(String, (usize, usize))> {
        let ids = widgets.iter().map(|(id, _)| id.clone());
        let mut all: Vec<_> = ids.zip(at(widgets, 4)).collect();
        all.sort();
        all
    }
    fn but(
        mut all: Vec<(String, (usize, usize))>,
        other: &[(&str, (usize, usize))],
    ) -> Vec<(String, (usize, usize))> {
        for (id, to) in other {
            all.iter_mut()
                .find(|(one, _)| one == id)
                .expect("it stands there")
                .1 = *to;
        }
        all
    }
    #[test]
    fn a_card_crosses_a_full_row_and_leaves_the_rows_around_it() {
        let desk = desk(&[
            ("a", Medium),
            ("b", Small),
            ("c", Medium),
            ("d", Medium),
            ("e", Small),
            ("f", Small),
            ("g", Small),
        ]);
        let start = on_four(&desk);
        let up = order_at(&desk, "e", 2., 0., 4);
        let there = but(
            start.clone(),
            &[("a", (0, 2)), ("b", (0, 0)), ("e", (2, 0))],
        );
        assert_eq!(on_four(&up), there);
        assert_eq!(order_at(&up, "e", 2., 2., 4), desk);
        for (id, x) in [("f", 0.), ("g", 2.)] {
            let next = order_at(&desk, id, x, 6., 4);
            let there = but(
                start.clone(),
                &[("d", (0, 8)), ("f", (0, 6)), ("g", (2, 6))],
            );
            assert_eq!(on_four(&next), there);
            assert_eq!(order_at(&next, id, x, 6., 4), next);
        }
    }
    #[test]
    fn a_small_card_crosses_a_taller_one_in_either_direction() {
        for size in [Large, Xlarge] {
            let desk = desk(&[("a", Small), ("b", Small), ("c", size), ("d", Medium)]);
            let high = size.span(4).1;
            // Each move of the pointer starts from what was shown before it.
            let mut next = desk.clone();
            for y in 0..=high * 2 {
                next = order_at(&next, "b", 2., y as f32 / 2., 4);
            }
            let there = [
                ("a", (0, high)),
                ("b", (2, high)),
                ("c", (0, 0)),
                ("d", (0, high + 2)),
            ];
            assert_eq!(on_four(&next), there.map(|(id, at)| (id.to_owned(), at)));
            for y in (0..=high * 2).rev() {
                next = order_at(&next, "b", 2., y as f32 / 2., 4);
            }
            assert_eq!(on_four(&next), on_four(&desk));
        }
    }
    #[test]
    fn the_last_small_card_moves_up_one_row() {
        let desk = desk(&[("a", Small), ("b", Medium), ("c", Small), ("d", Small)]);
        let next = order_at(&desk, "d", 0., 2., 4);
        let there = [("a", (0, 0)), ("b", (0, 4)), ("c", (2, 0)), ("d", (0, 2))];
        assert_eq!(on_four(&next), there.map(|(id, at)| (id.to_owned(), at)));
        assert_eq!(on_four(&order_at(&next, "d", 0., 4., 4)), on_four(&desk));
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
    fn what_is_not_seen_keeps_its_place_and_its_size() {
        let all = desk(&[("a", Small), ("x", Large), ("b", Medium), ("y", Icon)]);
        let order = [all[2].clone(), all[0].clone()];
        assert_eq!(ids(&reordered(&all, &order)), "bxay");
        assert_eq!(reordered(&all, &order)[2], all[0]);
        assert_eq!(reordered(&all, &[]), all);
    }
}
