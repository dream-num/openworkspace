//! Where words stand in a body as it is drawn: a paragraph that is cited may be drawn in several texts, and with other
//! spaces and line ends than it was counted with.

use super::{Block, Body};
use std::ops::Range;

/// A part of one text that is marked.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// Which of the outermost blocks it is in.
    pub block: usize,
    /// The place of the text, as `draw` names it.
    pub text: String,
    pub range: Range<usize>,
}

/// Words without what is between them.
pub fn squeezed(words: &str) -> String {
    words.chars().filter(|letter| !is_gap(*letter)).collect()
}
fn is_gap(letter: char) -> bool {
    letter.is_whitespace() || letter == '\u{feff}'
}

/// Where the words stand that have the same ones `before` times ahead of them, or the last of them where the body that
/// is drawn has fewer.
pub fn find(body: &Body, words: &str, before: usize) -> Vec<Mark> {
    let wanted = squeezed(words);
    if wanted.is_empty() {
        return vec![];
    }
    let mut texts = vec![];
    for (at, block) in body.blocks.iter().enumerate() {
        let from = texts.len();
        gather(block, format!(".{at}"), &mut texts);
        texts[from..].iter_mut().for_each(|text| text.0 = at);
    }
    // The text and the place in it that each byte of the squeezed letters comes from.
    let (mut all, mut places) = (String::new(), vec![]);
    for (number, (_, _, text)) in texts.iter().enumerate() {
        for (at, letter) in text.char_indices().filter(|(_, letter)| !is_gap(*letter)) {
            all.push(letter);
            places.resize(all.len(), (number, at..at + letter.len_utf8()));
        }
    }
    let Some((start, _)) = all.match_indices(&wanted).take(before + 1).last() else {
        return vec![];
    };
    let (first, last) = (&places[start], &places[start + wanted.len() - 1]);
    let touched = texts.iter().enumerate().take(last.0 + 1).skip(first.0);
    touched
        .filter(|(_, (_, _, text))| !text.chars().all(is_gap))
        .map(|(number, (block, name, text))| {
            let from = if number == first.0 { first.1.start } else { 0 };
            let to = if number == last.0 {
                last.1.end
            } else {
                text.len()
            };
            Mark {
                block: *block,
                text: name.clone(),
                range: from..to,
            }
        })
        .collect()
}

/// Every text in a block, with the name that `draw` gives its place.
fn gather(block: &Block, name: String, out: &mut Vec<(usize, String, String)>) {
    let within = |blocks: &[Block], path: &str, out: &mut Vec<_>| {
        for (at, block) in blocks.iter().enumerate() {
            gather(block, format!("{path}.{at}"), out);
        }
    };
    match block {
        Block::Text(text) => out.push((0, name, text.words())),
        Block::Code(code) => out.push((0, name, code.clone())),
        Block::Panel { blocks, .. } | Block::Quote { blocks, .. } => within(blocks, &name, out),
        Block::List { items, .. } => {
            for (number, item) in items.iter().enumerate() {
                within(item, &format!("{name}.{number}"), out);
            }
        }
        Block::Table(rows) => {
            for (number, row) in rows.iter().enumerate() {
                for (place, cell) in row.iter().enumerate() {
                    for (at, line) in cell.lines.iter().enumerate() {
                        out.push((0, format!("{name}.{number}.{place}.{at}"), line.words()));
                    }
                }
            }
        }
        Block::Pictures(_) | Block::Rule => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{plain, simple};

    fn marked(body: &Body, words: &str, before: usize) -> Vec<(String, Range<usize>)> {
        let marks = find(body, words, before).into_iter();
        marks.map(|mark| (mark.text, mark.range)).collect()
    }

    #[test]
    fn a_paragraph_is_found_where_it_is_drawn() {
        let html = "<p>Dear  Ada,</p><ul><li>one</li><li>two <b>bold</b>\nwords</li></ul>\
            <table><tr><td>a</td><td>b\u{e9}</td></tr></table><blockquote><p>one</p></blockquote>";
        let body = simple(html).unwrap();
        assert_eq!(marked(&body, "Dear Ada,", 0), [(".0".into(), 0..9)]);
        assert_eq!(
            marked(&body, "two bold words", 0),
            [(".1.1.0".into(), 0..14)]
        );
        assert_eq!(marked(&body, "b\u{e9}", 0), [(".2.0.1.0".into(), 0..3)]);
        // The same words twice: the second time, or as near to it as the body goes.
        assert_eq!(marked(&body, "one", 1), [(".3.0".into(), 0..3)]);
        assert_eq!(marked(&body, "one", 7), [(".3.0".into(), 0..3)]);
        assert_eq!(find(&body, "one", 1)[0].block, 3);
        assert!(marked(&body, "three", 0).is_empty());
        assert!(marked(&body, " \n", 0).is_empty());
    }

    #[test]
    fn a_paragraph_of_several_lines_is_marked_on_each() {
        let body = plain("Hello\n\nfirst line\nand the second, all of it\n\nBye");
        let marks = find(&body, "first line and the second", 0);
        assert_eq!(marks.len(), 2, "{marks:?}");
        assert_eq!(marks[0].range, 0..10);
        assert_eq!(marks[1].range, 0..14);
    }
}
