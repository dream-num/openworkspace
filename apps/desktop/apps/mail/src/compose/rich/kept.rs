//! What a draft from elsewhere holds that the field cannot edit, such as a table: a piece of the text stands for it, it
//! is shown under the field, and it goes out as it came until somebody removes it.

use super::*;
use crate::body::parts::{Part, parts};

/// The parts that stay as they are, and the sheets of styles they were written with.
#[derive(Debug, Default, PartialEq)]
pub struct Layouts {
    pub(super) styles: String,
    all: Vec<Kept>,
}
#[derive(Debug, PartialEq)]
pub struct Kept {
    pub name: String,
    pub(super) html: String,
    /// What it says, for whoever reads the mail as plain text.
    words: String,
}

impl Rich {
    /// Reads a layout: what can be edited as text, and the rest as pieces of it. `names` are those of a table and of
    /// any other layout.
    pub(super) fn of_layout(html: &str, names: [&str; 2]) -> Self {
        let (styles, parts) = parts(html, |body| Self::of_body(body).says(body));
        let (mut rich, mut all) = (Self::plain(""), vec![]);
        let mut counts = [0; 2];
        for (at, part) in parts.into_iter().enumerate() {
            if at > 0 {
                rich.add("\n", Look::default());
            }
            let html = match part {
                Part::Taken(body) => {
                    // A paragraph keeps its distance from what is above it.
                    let apart =
                        matches!(body.blocks.first(), Some(Block::Text(text)) if text.apart);
                    if apart && at > 0 {
                        rich.add("\n", Look::default());
                    }
                    rich.add_blocks(&body.blocks, "");
                    continue;
                }
                Part::Kept(html) => html,
            };
            let styled = format!("{styles}{html}");
            let is_table =
                simple(&styled).is_ok_and(|body| matches!(&body.blocks[..], [Block::Table(_)]));
            let which = usize::from(!is_table);
            counts[which] += 1;
            let name = match counts[which] {
                1 => names[which].to_owned(),
                count => format!("{} {count}", names[which]),
            };
            let look = Look {
                kept: Some(all.len()),
                ..Look::default()
            };
            rich.add(&format!("[{name}]"), look);
            all.push(Kept {
                words: Self::of_body(&readable(&styled)).text,
                name,
                html,
            });
        }
        rich.kept = Rc::new(Layouts { styles, all });
        rich
    }

    /// The layouts that are still in the text, with their places in it.
    pub fn kept(&self) -> impl Iterator<Item = (Range<usize>, usize, &Kept)> {
        let pieces = self.marks();
        pieces.filter_map(|(place, look)| {
            let at = look.kept?;
            Some((place, at, self.kept.all.get(at)?))
        })
    }
    /// How many layouts there were, for each of which there is `layout`.
    pub fn layouts(&self) -> usize {
        self.kept.all.len()
    }
    /// The HTML and the words of a layout, to be drawn.
    pub fn layout(&self, at: usize) -> (String, String) {
        let kept = &self.kept.all[at];
        (
            format!("{}{}", self.kept.styles, kept.html),
            kept.words.clone(),
        )
    }

    /// The text as those read it who see no layout.
    pub fn words(&self) -> String {
        let mut out = self.text.clone();
        let kept: Vec<_> = self.kept().collect();
        for (place, _, kept) in kept.into_iter().rev() {
            out.replace_range(place, &kept.words);
        }
        out
    }

    /// Takes a layout out, with its line where nothing else stands in it. Answers where the cursor stands then.
    pub fn take_out(&mut self, at: usize) -> Option<usize> {
        let found = self.kept().find(|(_, index, _)| *index == at);
        let mut place = found.map(|(place, ..)| place)?;
        let begins = place.start == 0 || self.text[..place.start].ends_with('\n');
        if begins && self.text[place.end..].starts_with('\n') {
            place.end += 1;
        }
        let start = place.start;
        self.replace(place, "", Look::default());
        Some(start)
    }

    /// Puts another text in the place of all that is written. What the field cannot edit stays under it, for whoever
    /// wrote the text did not see it.
    pub fn write_anew(&mut self, text: &str) {
        let kept: Vec<_> = self
            .kept()
            .map(|(place, at, _)| (self.text[place].to_owned(), at))
            .collect();
        let mut new = Self {
            kept: self.kept.clone(),
            ..Self::plain(text)
        };
        for (name, at) in kept {
            let look = Look {
                kept: Some(at),
                ..Look::default()
            };
            new.add("\n", Look::default());
            new.add(&name, look);
        }
        *self = new;
    }
}
