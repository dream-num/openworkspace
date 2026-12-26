//! A page drawn from the lines of text the workspace keeps of a file, so that the length of a paragraph, the figures in
//! it and the cells of a table are the file's own. Only where a file has no text yet is the drawing made up, from its
//! id, so that it stays the same. It is as wide as its place, 120 units, and cut off at the foot.

use super::paper::{Chance, Colors, Paper, amount, columns, ems, is_heading, is_point, rows_of};
use crate::{desk::paper::lines_of, file::File};
use gpui::{
    Bounds, Hsla, IntoElement, PathBuilder, Pixels, Point, Styled, Window, canvas, fill, point, px,
    size,
};
use ows_ui::desk::Tints;
use std::f32::consts::PI;

type At = (f32, f32);
const LEFT: f32 = 11.;
const FULL: f32 = 98.;
/// How wide a letter of a text is.
const EM: f32 = 4.;
/// The hues of several things side by side.
const HUES: [usize; 6] = [4, 2, 5, 1, 3, 0];

#[derive(Clone, Debug, PartialEq)]
enum Shape {
    /// From its upper left corner, turned by so many degrees around a point.
    Block {
        at: At,
        size: At,
        round: f32,
        turn: Option<(f32, At)>,
    },
    Line(Vec<At>, f32),
    /// From a point along curves, each with its two handles and its end.
    Curve(At, Vec<[At; 3]>, f32),
    /// A part of a ring, from the top and with the clock.
    Ring {
        at: At,
        r: f32,
        part: f32,
        width: f32,
    },
    Area(Vec<At>),
}

/// What a page is drawn with.
struct Pen {
    marks: Vec<(Shape, Hsla)>,
    colors: Colors,
    hues: [Hsla; 6],
    chance: Chance,
    turn: Option<(f32, At)>,
}
impl Pen {
    fn block(&mut self, at: At, size: At, round: f32, color: Hsla) {
        let turn = self.turn;
        let block = Shape::Block {
            at,
            size,
            round,
            turn,
        };
        self.marks.push((block, color));
    }
    fn dot(&mut self, (x, y): At, r: f32, color: Hsla) {
        self.block((x - r, y - r), (2. * r, 2. * r), r, color);
    }
    fn line(&mut self, points: Vec<At>, width: f32, color: Hsla) {
        self.marks.push((Shape::Line(points, width), color));
    }
    /// A line of text, `strong` as its ink.
    fn bar(&mut self, x: f32, y: f32, wide: f32, strong: f32) {
        self.thick(x, y, wide, 2.6, strong);
    }
    fn thick(&mut self, x: f32, y: f32, wide: f32, high: f32, strong: f32) {
        let ink = self.colors.ink.opacity(strong);
        self.stroke(x, y, wide, high, ink);
    }
    fn stroke(&mut self, x: f32, y: f32, wide: f32, high: f32, color: Hsla) {
        self.block((x, y - high / 2.), (wide.max(1.), high), high / 2., color);
    }
    /// A fine line over the whole width.
    fn rule(&mut self, y: f32) {
        let ink = self.colors.ink.opacity(0.12);
        self.block((0., y - 0.25), (120., 0.5), 0., ink);
    }
    fn hue(&self, at: usize) -> Hsla {
        self.hues[HUES[at % 6]]
    }
    fn tone(&self, strong: f32) -> Hsla {
        self.colors.tone.opacity(strong)
    }

    fn prose(&mut self, file: &File, callout: bool) {
        let own = lines_of(file);
        let made = own.is_empty();
        let several = own.len() > 1;
        let count = |line: &&String| line.contains(|sign: char| sign.is_ascii_digit());
        // A text that opens on figures shows them as one.
        let counted = !callout
            && own.first().is_some_and(|line| count(&line))
            && own.iter().filter(count).count() > 1;
        let lines = if made {
            let line = |at: usize| {
                let next = self.chance.next();
                match at % 3 {
                    0 => "\u{4e00}".repeat((4. + next * 5.).round() as usize),
                    _ => "\u{4e00}".repeat((26. + next * 40.).round() as usize) + "\u{3002}",
                }
            };
            (0..9).map(line).collect()
        } else {
            own
        };
        // A short text is set larger, so that its page is not left half empty.
        let rows: f32 = (lines.iter())
            .map(|line| match line {
                line if is_heading(line) => 2.,
                line if is_point(line) => 1.2,
                line => (ems(line) * EM / FULL).ceil() + 0.4,
            })
            .sum();
        let airy = (15. / (rows + if counted { 6. } else { 0. })).clamp(1., 1.45);
        let em = EM * airy;
        let step = 7.4 * (1. + (airy - 1.) / 3.);
        let mut y = 4.;
        for (at, line) in lines.iter().enumerate() {
            if y > 196. {
                return;
            }
            let long = ems(line) * em;
            if is_heading(line) {
                y += if at > 0 { 5. } else { 0. };
                self.thick(LEFT, y, (ems(line) * 5.4).min(FULL), 3.2, 0.42);
                y += 9.4;
            } else if is_point(line) {
                self.dot((LEFT + 2.4, y), 2.2, self.tone(0.75));
                self.bar(LEFT + 9., y, long.min(FULL - 9.), 0.15);
                y += step + 1.6;
            } else if callout && at == 0 && several {
                y += self.callout(y, long);
            } else {
                y = self.paragraph(line, em, step, y);
                if counted && at == 0 {
                    self.graph(y);
                    y += 47.;
                }
            }
        }
    }
    /// What a smart document says first, set off by its color.
    fn callout(&mut self, y: f32, long: f32) -> f32 {
        let wide = FULL - 24.;
        let deep = (long / wide).ceil().min(4.) * 7.4 + 13.;
        self.block((LEFT, y - 1.), (FULL, deep), 5., self.tone(0.15));
        self.dot((LEFT + 9., y + deep / 2. - 1.), 4., self.tone(0.6));
        let (mut from, mut at) = (0., y + 8.);
        while from < long && at < y + deep {
            self.bar(LEFT + 18., at, (long - from).min(wide), 0.3);
            (from, at) = (from + wide, at + 7.4);
        }
        deep + 11.
    }
    /// The lines of a paragraph, with the figures in it in the page's color.
    fn paragraph(&mut self, line: &str, em: f32, step: f32, mut y: f32) -> f32 {
        let long = ems(line) * em;
        let figures: Vec<_> = (figures(line).into_iter())
            .map(|(before, own)| (ems(before) * em, ems(own) * em))
            .collect();
        let mut from = 0.;
        while from < long && y < 200. {
            self.bar(LEFT, y, (long - from).min(FULL), 0.15);
            for (at, wide) in &figures {
                if (from..from + FULL).contains(at) {
                    let wide = wide.min(FULL - at + from);
                    self.stroke(LEFT + at - from, y, wide, 2.6, self.tone(0.9));
                }
            }
            (from, y) = (from + FULL, y + step);
        }
        y + 3.4
    }
    fn graph(&mut self, y: f32) {
        let points: Vec<At> = (0..6)
            .map(|at| {
                let at = at as f32;
                let high = y + 31. - at * 3.6 - self.chance.next() * 8.;
                (LEFT + 7. + at * 16.8, high)
            })
            .collect();
        self.block((LEFT, y), (FULL, 38.), 5., self.tone(0.13));
        let end = points[5];
        self.line(points, 2.4, self.tone(1.));
        self.dot(end, 3.4, self.tone(1.));
    }

    fn cells(&mut self, file: &File) {
        let mut rows = rows_of(file);
        if rows.len() < 2 {
            let row = |_| {
                let words = "\u{4e00}".repeat(3 + (self.chance.next() * 4.).round() as usize);
                let mut some = || (self.chance.next() * 90_000.).round().to_string();
                vec![words, some(), some()]
            };
            rows = (0..18).map(row).collect();
        }
        let widths: &[f32] = match columns(&rows) {
            0 | 1 => &[120.],
            2 => &[66., 54.],
            3 => &[48., 36., 36.],
            _ => &[36., 28., 28., 28.],
        };
        let last = widths.len() - 1;
        // The largest figures of the last column stand out, except a total, which is always the largest.
        let mut values: Vec<f64> = (rows.iter())
            .filter_map(|row| amount(row.get(last)?))
            .collect();
        values.sort_by(|a, b| b.total_cmp(a));
        let large = values.get(3.min(values.len().saturating_sub(1)));
        let large = large.copied().unwrap_or(f64::INFINITY);
        for row in 0..18 {
            self.rule(row as f32 * 11.6);
            let y = row as f32 * 11.6 + 5.9;
            let mut x = 0.;
            for (column, width) in widths.iter().enumerate() {
                let cell = rows.get(row).and_then(|cells| cells.get(column));
                if let Some(cell) = cell.filter(|cell| !cell.is_empty()) {
                    let value = amount(cell);
                    let wide = (ems(cell) * EM).min(width - 9.);
                    let at = match (value, column) {
                        (Some(_), _) => x + width - 5. - wide,
                        (None, 0) => x + 8.,
                        (None, _) => x + 5.,
                    };
                    if row > 0 && column == last && value.is_some_and(|value| value >= large) {
                        self.block((at - 4., y - 3.6), (wide + 8., 7.2), 3.6, self.tone(0.26));
                    }
                    let strong = match (row, column) {
                        (0, _) => 0.5,
                        (_, 0) => 0.34,
                        _ => 0.24,
                    };
                    self.thick(at, y, wide, 2.4, strong);
                }
                x += width;
            }
        }
        let mut x = 0.;
        for width in &widths[..last] {
            x += width;
            let ink = self.colors.ink.opacity(0.12);
            self.block((x - 0.25, 0.), (0.5, 200.), 0., ink);
        }
    }

    /// One of three figures a slide may show: bars, a part of the whole, or a rising line.
    fn deck(&mut self) {
        match (self.chance.next() * 3.) as usize {
            0 => {
                for at in 0..5 {
                    let step = at as f32;
                    let high = 20. + step * 7.4 + self.chance.next() * 9.;
                    let color = self.tone(if at == 4 { 1. } else { 0.34 });
                    let corner = (LEFT + step * 20.6, 66. - high);
                    self.block(corner, (15.6, high), 3.4, color);
                }
            }
            1 => {
                let part = 0.45 + self.chance.next() * 0.35;
                for (part, color) in [(1., self.tone(0.24)), (part, self.tone(1.))] {
                    let ring = Shape::Ring {
                        at: (34., 36.),
                        r: 19.,
                        part,
                        width: 11.,
                    };
                    self.marks.push((ring, color));
                }
                for (at, y) in [18., 30., 42., 54.].into_iter().enumerate() {
                    let wide = 20. + self.chance.next() * 20.;
                    let (high, strong) = if at == 0 { (3.6, 0.42) } else { (2.6, 0.18) };
                    self.thick(69., y, wide, high, strong);
                }
            }
            _ => {
                let points: Vec<At> = (0..7)
                    .map(|step| step as f32)
                    .map(|step| (step * 20., 58. - step * 6.2 - self.chance.next() * 12.))
                    .collect();
                let under = [&points[..], &[(120., 200.), (0., 200.)]].concat();
                self.marks.push((Shape::Area(under), self.tone(0.2)));
                let dot = points[4];
                self.line(points, 2.8, self.tone(1.));
                self.dot(dot, 4., self.tone(1.));
            }
        }
    }

    /// A board's notes, and what joins them.
    fn notes(&mut self) {
        for at in 0..96 {
            let place = |at: usize| 6. + at as f32 * 15.4;
            let ink = self.colors.ink.opacity(0.2);
            self.dot((place(at % 8), place(at / 8)), 0.8, ink);
        }
        let ink = self.colors.ink.opacity(0.32);
        for (from, by) in [
            ((38., 22.), [(56., 22.), (50., 20.), (70., 18.)]),
            ((34., 34.), [(42., 44.), (44., 46.), (50., 50.)]),
            ((84., 30.), [(92., 40.), (92., 44.), (96., 52.)]),
        ] {
            self.marks.push((Shape::Curve(from, vec![by], 1.3), ink));
        }
        let spots = [(12., 6.), (68., 2.), (40., 44.), (84., 50.), (8., 58.)];
        for (at, (x, y)) in spots.into_iter().enumerate() {
            self.turn = Some((self.chance.next() * 9. - 4.5, (x + 14., y + 13.)));
            let color = self.hue(at).opacity(0.42);
            self.block((x, y), (29., 27.), 2.4, color);
            let wide = 12. + self.chance.next() * 7.;
            self.bar(x + 5., y + 8., wide, 0.42);
            let wide = 9. + self.chance.next() * 9.;
            self.bar(x + 5., y + 14., wide, 0.24);
        }
        self.turn = None;
    }

    fn records(&mut self) {
        for row in 0..12 {
            let y = 6. + row as f32 * 14.5;
            let other = (self.chance.next() * 3.) as usize;
            let hue = self.hue(row + other);
            self.dot((LEFT + 4.4, y), 4.4, hue.opacity(0.5));
            let wide = 20. + self.chance.next() * 18.;
            self.bar(LEFT + 14., y, wide, 0.34);
            let wide = 16. + self.chance.next() * 20.;
            let other = (self.chance.next() * 6.) as usize;
            let hue = self.hue(other);
            self.block((71., y - 4.), (wide, 8.), 4., hue.opacity(0.32));
            self.rule(y + 7.2);
        }
    }

    /// The text of a flow names its steps in order.
    fn steps(&mut self, file: &File) {
        let lines = lines_of(file);
        let named = lines.first().map(|line| line.split('\u{2192}'));
        let named: Vec<f32> =
            named.map_or(vec![], |all| all.map(|step| ems(step.trim())).collect());
        let steps = if named.len() > 1 {
            named
        } else {
            [8., 12., 10.].map(|letters| letters * 0.54).to_vec()
        };
        for (at, long) in steps.into_iter().take(5).enumerate() {
            let wide = (long * 5. + 16.).clamp(30., 74.);
            let (y, left) = (10. + at as f32 * 26., 60. - wide / 2.);
            let first = at == 0;
            if !first {
                let ink = self.colors.ink.opacity(0.3);
                self.block((59.2, y - 17.), (1.6, 8.), 0., ink);
            }
            let ground = self.tone(if first { 0.85 } else { 0.18 });
            self.block((left, y - 9.), (wide, 18.), 9., ground);
            if first {
                let paper = self.colors.paper.opacity(0.95);
                self.stroke(left + 11., y, wide - 22., 2.8, paper);
            } else {
                self.dot((left + 9., y), 3.4, self.tone(1.));
                self.thick(left + 16., y, wide - 26., 2.8, 0.4);
            }
        }
    }

    fn questions(&mut self) {
        for at in 0..4 {
            let y = 6. + at as f32 * 44.;
            let chosen = (self.chance.next() * 3.) as usize;
            let wide = 46. + self.chance.next() * 36.;
            self.thick(LEFT, y, wide, 3.2, 0.42);
            for option in 0..3 {
                let y = y + 11. + option as f32 * 9.4;
                let at = (LEFT + 3.6, y);
                if option == chosen {
                    self.dot(at, 3.6, self.tone(1.));
                } else {
                    let ring = Shape::Ring {
                        at,
                        r: 3.,
                        part: 1.,
                        width: 1.2,
                    };
                    self.marks.push((ring, self.colors.ink.opacity(0.35)));
                }
                let wide = 24. + self.chance.next() * 40.;
                self.bar(LEFT + 11., y, wide, 0.15);
            }
        }
    }

    fn web(&mut self) {
        self.block((0., 0.), (120., 52.), 0., self.tone(0.2));
        let first = (30. + self.chance.next() * 20., 26.);
        let second = (84. + self.chance.next() * 14., 20.);
        let hills = vec![
            (0., 52.),
            first,
            (62., 46.),
            second,
            (120., 44.),
            (120., 52.),
        ];
        self.marks.push((Shape::Area(hills), self.tone(0.42)));
        let wide = 40. + self.chance.next() * 20.;
        self.thick(LEFT, 10., wide, 4., 0.5);
        self.bar(LEFT, 18., 34., 0.26);
        for at in 0..3 {
            let x = LEFT + at as f32 * 34.;
            self.block((x, 62.), (30., 26.), 3., self.tone(0.16));
            let wide = 16. + self.chance.next() * 12.;
            self.bar(x, 95., wide, 0.3);
        }
        for y in [108., 116., 124., 132.] {
            let wide = 60. + self.chance.next() * 38.;
            self.bar(LEFT, y, wide, 0.15);
        }
    }

    fn wave(&mut self) {
        for at in 0..17 {
            let place = at as f32;
            let high = 8. + self.chance.next() * 44. * ((place + 1.) / 18. * PI).sin();
            let color = self.tone(if at < 7 { 1. } else { 0.35 });
            let corner = (LEFT + place * 5.8, 38. - high / 2.);
            self.block(corner, (3., high), 1.5, color);
        }
    }
}

/// The numbers in a text, each with what stands before it.
fn figures(line: &str) -> Vec<(&str, &str)> {
    let mut found = vec![];
    let mut from = 0;
    while let Some(at) = line[from..].find(|sign: char| sign.is_ascii_digit()) {
        let begins = from + at;
        let rest = &line[begins..];
        let end = rest.find(|sign: char| !(sign.is_ascii_digit() || matches!(sign, '.' | ',')));
        let mut end = begins + end.unwrap_or(rest.len());
        if line[end..].starts_with('%') {
            end += 1;
        }
        found.push((&line[..begins], &line[begins..end]));
        from = end;
    }
    found
}

/// The marks of a page, or none where nothing is known of how such a file looks.
fn marks(file: &File, paper: Paper, colors: Colors, tints: &Tints) -> Vec<(Shape, Hsla)> {
    let mut pen = Pen {
        marks: vec![],
        colors,
        hues: std::array::from_fn(|at| tints.hue(at)),
        chance: Chance::of(&file.id),
        turn: None,
    };
    match paper {
        Paper::Doc | Paper::Pdf => pen.prose(file, false),
        Paper::SmartDoc => pen.prose(file, true),
        Paper::Sheet => pen.cells(file),
        Paper::Slide => pen.deck(),
        Paper::Board => pen.notes(),
        Paper::Base => pen.records(),
        Paper::Flow => pen.steps(file),
        Paper::Form => pen.questions(),
        Paper::Site => pen.web(),
        Paper::Audio => pen.wave(),
        Paper::Other => {}
    }
    pen.marks
}

/// The drawing of a file, over the whole of its place.
pub fn drawing(file: &File, paper: Paper, colors: Colors, tints: &Tints) -> impl IntoElement {
    let marks = marks(file, paper, colors, tints);
    canvas(
        |_, _, _| {},
        move |place, (), window, _| {
            let unit = f32::from(place.size.width) / 120.;
            for (shape, color) in &marks {
                draw(shape, *color, place, unit, window);
            }
        },
    )
    .size_full()
}
fn draw(shape: &Shape, color: Hsla, place: Bounds<Pixels>, unit: f32, window: &mut Window) {
    let to = |(x, y): At| place.origin + point(px(x * unit), px(y * unit));
    let path = match shape {
        Shape::Block {
            at,
            size: (wide, high),
            round,
            turn: None,
        } => {
            // What lies under the foot is not seen.
            if at.1 * unit > place.size.height.into() {
                return;
            }
            let mut bounds = Bounds::new(to(*at), size(px(wide * unit), px(high * unit)));
            // Fine lines are all as fine as each other: each covers whole dots of the screen.
            let dot = 1. / window.scale_factor();
            let fine = |long: Pixels| f32::from(long) < 2. * dot;
            let whole = |at: Pixels| px((f32::from(at) / dot).round() * dot);
            if fine(bounds.size.height) {
                // The first one lies on the edge, half of it outside.
                let y = whole(bounds.origin.y.max(place.origin.y));
                (bounds.origin.y, bounds.size.height) = (y, px(dot));
            }
            if fine(bounds.size.width) {
                (bounds.origin.x, bounds.size.width) = (whole(bounds.origin.x), px(dot));
            }
            return window.paint_quad(fill(bounds, color).corner_radii(px(round * unit)));
        }
        Shape::Block {
            at: (x, y),
            size: (wide, high),
            round,
            turn: Some((degrees, around)),
        } => {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let turned = |x: f32, y: f32| {
                let (x, y) = (x - around.0, y - around.1);
                to((around.0 + x * cos - y * sin, around.1 + x * sin + y * cos))
            };
            let (right, foot) = (x + wide, y + high);
            let mut path = PathBuilder::fill();
            path.move_to(turned(x + round, *y));
            path.line_to(turned(right - round, *y));
            path.curve_to(turned(right, y + round), turned(right, *y));
            path.line_to(turned(right, foot - round));
            path.curve_to(turned(right - round, foot), turned(right, foot));
            path.line_to(turned(x + round, foot));
            path.curve_to(turned(*x, foot - round), turned(*x, foot));
            path.line_to(turned(*x, y + round));
            path.curve_to(turned(x + round, *y), turned(*x, *y));
            path.close();
            path
        }
        Shape::Line(points, width) => {
            let mut path = PathBuilder::stroke(px(width * unit));
            along(&mut path, points, to);
            path
        }
        Shape::Area(points) => {
            let mut path = PathBuilder::fill();
            along(&mut path, points, to);
            path.close();
            path
        }
        Shape::Curve(from, by, width) => {
            let mut path = PathBuilder::stroke(px(width * unit));
            path.move_to(to(*from));
            for [first, second, end] in by {
                path.cubic_bezier_to(to(*end), to(*first), to(*second));
            }
            path
        }
        Shape::Ring { at, r, part, width } => {
            let on = |part: f32| {
                let (sin, cos) = (part * 2. * PI).sin_cos();
                to((at.0 + r * sin, at.1 - r * cos))
            };
            let radii = point(px(r * unit), px(r * unit));
            let mut path = PathBuilder::stroke(px(width * unit));
            path.move_to(on(0.));
            // An arc says nothing of a way that ends where it began, so it goes in halves.
            path.arc_to(radii, px(0.), false, true, on(part / 2.));
            path.arc_to(radii, px(0.), false, true, on(*part));
            path
        }
    };
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
fn along(path: &mut PathBuilder, points: &[At], to: impl Fn(At) -> Point<Pixels>) {
    for (at, place) in points.iter().enumerate() {
        match at {
            0 => path.move_to(to(*place)),
            _ => path.line_to(to(*place)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_figures_of_a_line_are_found() {
        let line = "Steady at 1,240 requests a second, 18% above.";
        let found = figures(line);
        assert_eq!(
            found.iter().map(|it| it.1).collect::<Vec<_>>(),
            ["1,240", "18%"]
        );
        assert_eq!(found[0].0, "Steady at ");
        assert!(figures("None").is_empty());
    }
}
