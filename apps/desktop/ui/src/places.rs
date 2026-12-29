//! Where the letters of a text stand once it is laid out.
//!
//! GPUI answers that from the left side of the text, even where its lines end at the right, and takes the letters to
//! follow each other from the left. What is drawn over a part of a text, or hears the pointer there, asks here.

use crate::flow::Rich;
use gpui::{Bounds, Pixels, Point, TextAlign, Window, point, px, size};
use std::ops::Range;

/// One letter as it is drawn, or several that are drawn as one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Letter {
    /// Where it is in the text.
    at: usize,
    row: usize,
    left: Pixels,
    right: Pixels,
}

pub struct Places {
    letters: Vec<Letter>,
    origin: Point<Pixels>,
    high: Pixels,
}

impl Places {
    /// The letters of a text that has got its place in the window, whose look the window still has.
    pub fn of(text: &Rich, window: &Window) -> Self {
        let layout = text.layout();
        let (bounds, align) = (layout.bounds(), window.text_style().text_align);
        let mut letters = vec![];
        let (mut first, mut row) = (0, 0);
        for line in layout.line_layouts() {
            let runs = line.runs();
            let drawn = runs.iter().flat_map(|run| run.glyphs.iter());
            let drawn: Vec<_> = drawn.map(|one| (one.index, one.position.x)).collect();
            let before = |run: usize| {
                runs[..run]
                    .iter()
                    .map(|run| run.glyphs.len())
                    .sum::<usize>()
            };
            let breaks = line.wrap_boundaries().iter();
            let breaks: Vec<_> = breaks.map(|at| before(at.run_ix) + at.glyph_ix).collect();
            let wide = line.unwrapped_layout.width;
            let laid = laid(&drawn, &breaks, wide, bounds.size.width, align);
            letters.extend(laid.map(|letter| Letter {
                at: first + letter.at,
                row: row + letter.row,
                ..letter
            }));
            first += line.len() + 1;
            row += breaks.len() + 1;
        }
        Self {
            letters,
            origin: bounds.origin,
            high: layout.line_height(),
        }
    }

    /// What a part of the text covers, row by row, without the spaces between two rows.
    pub fn rows(&self, text: &str, part: Range<usize>) -> Vec<Bounds<Pixels>> {
        let is_space = |letter: &Letter| {
            let mut from = text.get(letter.at..).unwrap_or_default().chars();
            from.next().is_some_and(char::is_whitespace)
        };
        let mut rows: Vec<(usize, Pixels, Pixels)> = vec![];
        for (at, letter) in self.letters.iter().enumerate() {
            let next = self.letters.get(at + 1);
            let is_last = next.is_none_or(|next| next.row != letter.row);
            if !part.contains(&letter.at) || is_last && is_space(letter) {
                continue;
            }
            match rows.last_mut().filter(|(row, ..)| *row == letter.row) {
                Some((_, _, right)) => *right = letter.right,
                None => rows.push((letter.row, letter.left, letter.right)),
            }
        }
        let rows = rows.into_iter().map(|(row, left, right)| {
            let corner = self.origin + point(left, self.high * row as f32);
            Bounds::new(corner, size(right - left, self.high))
        });
        rows.collect()
    }

    /// The upper left corner of a part of the text that is drawn over.
    pub fn corner(&self, part: Range<usize>) -> Option<Point<Pixels>> {
        let mut letters = self.letters.iter();
        let letter = letters.find(|letter| part.contains(&letter.at))?;
        Some(self.origin + point(letter.left, self.high * letter.row as f32))
    }
    pub fn high(&self) -> Pixels {
        self.high
    }
}

/// The letters of one line, which has breaks before some of them, in a room.
fn laid(
    drawn: &[(usize, Pixels)],
    breaks: &[usize],
    wide: Pixels,
    room: Pixels,
    align: TextAlign,
) -> impl Iterator<Item = Letter> {
    let starts = std::iter::once(0).chain(breaks.iter().copied());
    starts.enumerate().flat_map(move |(row, from)| {
        let to = breaks.get(row).copied().unwrap_or(drawn.len());
        let left_of = move |at: usize| drawn.get(at).map_or(wide, |(_, left)| *left);
        let start = if row == 0 { px(0.) } else { left_of(from) };
        let free = room - (left_of(to) - start);
        let aside = match align {
            TextAlign::Left => px(0.),
            TextAlign::Center => free / 2.,
            TextAlign::Right => free,
        };
        (from..to).map(move |at| Letter {
            at: drawn[at].0,
            row,
            left: aside + left_of(at) - start,
            right: aside + left_of(at + 1) - start,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows of a part of a text whose letters are all ten wide, in a room of a hundred.
    fn rows(
        text: &str,
        drawn: Vec<usize>,
        breaks: &[usize],
        align: TextAlign,
        part: &str,
    ) -> Vec<(f32, f32, f32)> {
        let drawn: Vec<_> = (drawn.iter().enumerate())
            .map(|(place, at)| (*at, px(place as f32 * 10.)))
            .collect();
        let wide = px(drawn.len() as f32 * 10.);
        let places = Places {
            letters: laid(&drawn, breaks, wide, px(100.), align).collect(),
            origin: point(px(0.), px(0.)),
            high: px(20.),
        };
        let from = text.find(part).unwrap();
        let rows = places.rows(text, from..from + part.len());
        let rows = rows
            .iter()
            .map(|row| (row.left().into(), row.right().into(), row.top().into()));
        rows.collect()
    }

    #[test]
    fn a_part_of_a_line_at_the_right_is_where_it_is_drawn() {
        let text = "one two three";
        let all = || (0..text.len()).collect();
        assert_eq!(
            rows(text, all(), &[8], TextAlign::Left, "two three"),
            [(40., 70., 0.), (0., 50., 20.)]
        );
        // Eight letters and a space above, five below, both at the right side of a room of ten.
        assert_eq!(
            rows(text, all(), &[8], TextAlign::Right, "two three"),
            [(60., 90., 0.), (50., 100., 20.)]
        );
    }

    #[test]
    fn letters_that_follow_from_the_right_are_covered_whole() {
        let text = "\u{623}\u{628} \u{62a}\u{62b}";
        let turned = || text.char_indices().rev().map(|(at, _)| at).collect();
        assert_eq!(
            rows(text, turned(), &[], TextAlign::Right, "\u{623}\u{628}"),
            [(80., 100., 0.)]
        );
        assert_eq!(
            rows(text, turned(), &[], TextAlign::Right, "\u{62a}\u{62b}"),
            [(50., 70., 0.)]
        );
    }
}
