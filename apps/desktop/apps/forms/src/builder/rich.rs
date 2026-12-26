//! A title or a description while it is written: its words, and how each piece of them looks. A list is the beginnings
//! of its lines, a dot or a number with a gap that nobody types, so that what a person writes themself stays theirs.
//! The server has the same as lines of runs, which end where UTF-16 counts them (`FormFormat` of the page).

use crate::{
    model::{Line, Run},
    said,
};
use std::ops::Range;

/// What stands between the sign of a line and its words.
const GAP: char = '\u{2002}';
const DOT: char = '\u{2022}';

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub link: Option<String>,
}
impl Look {
    /// What is typed behind a piece looks like it, but is no longer the link.
    fn next(&self) -> Self {
        Self {
            link: None,
            ..self.clone()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Dots,
    Numbers,
}
impl List {
    fn word(self) -> &'static str {
        match self {
            Self::Dots => "ul",
            Self::Numbers => "ol",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rich {
    pub text: String,
    /// How many bytes look how, from the first to the last.
    runs: Vec<(usize, Look)>,
    /// Whether lines can be a list.
    lists: bool,
}

/// The sign at the beginning of a line, and how long it is.
fn sign(line: &str) -> Option<(List, usize)> {
    let end = line.find(GAP)?;
    let (before, long) = (&line[..end], end + GAP.len_utf8());
    if before == DOT.encode_utf8(&mut [0; 4]) {
        return Some((List::Dots, long));
    }
    let digits = before.strip_suffix('.')?;
    let counts = !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit());
    counts.then_some((List::Numbers, long))
}
fn sign_of(list: List, count: usize) -> String {
    match list {
        List::Dots => format!("{DOT}{GAP}"),
        List::Numbers => format!("{count}.{GAP}"),
    }
}

impl Rich {
    /// `lists` is for a description: a title has none.
    pub fn new(words: &str, format: Option<&[Line]>, lists: bool) -> Self {
        let mut rich = Self {
            lists,
            ..Self::default()
        };
        let mut count = 0;
        for (at, words) in words.split('\n').enumerate() {
            let line = format.and_then(|format| format.get(at));
            let list = match line.and_then(|line| line.list.as_deref()) {
                Some("ol") if lists => Some(List::Numbers),
                Some("ul") if lists => Some(List::Dots),
                _ => None,
            };
            if at > 0 {
                rich.push("\n", Look::default());
            }
            count = if list == Some(List::Numbers) {
                count + 1
            } else {
                0
            };
            if let Some(list) = list {
                rich.push(&sign_of(list, count), Look::default());
            }
            let mut from = 0;
            for run in line.iter().flat_map(|line| &line.runs) {
                let to = byte_at(words, run.end).max(from);
                let look = Look {
                    bold: run.bold == Some(true),
                    italic: run.italic == Some(true),
                    underline: run.underline == Some(true),
                    link: run.link.clone(),
                };
                rich.push(&words[from..to], look);
                from = to;
            }
            rich.push(&words[from..], Look::default());
        }
        rich
    }
    /// The words and the lines as the server has them. A text that looks like any other has no lines.
    pub fn said(&self) -> (String, Option<Vec<Line>>) {
        let (mut words, mut format) = (vec![], vec![]);
        let mut formatted = false;
        for place in self.lines() {
            let line = &self.text[place.clone()];
            let sign = sign(line).filter(|_| self.lists);
            let long = sign.map_or(0, |(_, long)| long);
            let mut runs: Vec<Run> = vec![];
            let mut end = 0;
            for (piece, look) in self.within(place.start + long..place.end) {
                end += self.text[piece].encode_utf16().count();
                formatted |= look != Look::default();
                let on = |on: bool| on.then_some(true);
                runs.push(Run {
                    end,
                    bold: on(look.bold),
                    italic: on(look.italic),
                    underline: on(look.underline),
                    link: look.link,
                    ..Run::default()
                });
            }
            formatted |= sign.is_some();
            words.push(&line[long..]);
            format.push(Line {
                list: sign.map(|(list, _)| list.word().to_owned()),
                runs,
                ..Line::default()
            });
        }
        (words.join("\n"), formatted.then_some(format))
    }

    fn push(&mut self, words: &str, look: Look) {
        self.text.push_str(words);
        add(&mut self.runs, words.len(), look);
    }
    /// The pieces of a part, and how each looks.
    fn within(&self, part: Range<usize>) -> Vec<(Range<usize>, Look)> {
        let mut found = vec![];
        let mut from = 0;
        for (long, look) in &self.runs {
            let piece = from.max(part.start)..(from + long).min(part.end);
            if piece.start < piece.end {
                found.push((piece, look.clone()));
            }
            from += long;
        }
        found
    }
    /// What does not look like any other text.
    pub fn marks(&self) -> Vec<(Range<usize>, Look)> {
        let mut found = self.within(0..self.text.len());
        found.retain(|(_, look)| *look != Look::default());
        found
    }
    /// Puts words in the place of a part.
    pub fn replace(&mut self, part: Range<usize>, words: &str, look: Look) {
        let mut runs = vec![];
        for (piece, look) in self.within(0..part.start) {
            add(&mut runs, piece.len(), look);
        }
        add(&mut runs, words.len(), look);
        for (piece, look) in self.within(part.end..self.text.len()) {
            add(&mut runs, piece.len(), look);
        }
        self.text.replace_range(part, words);
        self.runs = runs;
    }
    pub fn dress(&mut self, part: Range<usize>, change: impl Fn(&mut Look)) {
        let mut runs = vec![];
        for (piece, look) in self.within(0..part.start) {
            add(&mut runs, piece.len(), look);
        }
        for (piece, mut look) in self.within(part.clone()) {
            change(&mut look);
            add(&mut runs, piece.len(), look);
        }
        for (piece, look) in self.within(part.end..self.text.len()) {
            add(&mut runs, piece.len(), look);
        }
        self.runs = runs;
    }
    /// Whether all of a part looks so.
    pub fn is(&self, part: &Range<usize>, so: impl Fn(&Look) -> bool) -> bool {
        let pieces = self.within(part.clone());
        !pieces.is_empty() && pieces.iter().all(|(_, look)| so(look))
    }
    /// How what is typed at a place would look: as what stands before it on its line, or behind it at the beginning.
    pub fn look_at(&self, at: usize) -> Look {
        let found = |at: usize| {
            let pieces = self.within(at..at + 1);
            pieces.first().map(|(_, look)| look.clone())
        };
        let begins = at == 0 || self.text[..at].ends_with(['\n', GAP]);
        if begins {
            let ends = self.text[at..].is_empty() || self.text[at..].starts_with('\n');
            let look = found(at).filter(|_| !ends).unwrap_or_default();
            return look.next();
        }
        let look = found(at - 1).unwrap_or_default();
        // In the middle of a link it is part of it.
        match found(at).is_some_and(|after| after.link == look.link) {
            true => look,
            false => look.next(),
        }
    }
    /// The link at a place, and all of its words.
    pub fn link_at(&self, at: usize) -> Option<(Range<usize>, String)> {
        let pieces = self.within(0..self.text.len());
        let touches = |piece: &Range<usize>| piece.start <= at && at <= piece.end;
        let link = pieces
            .iter()
            .find(|(piece, look)| touches(piece) && look.link.is_some());
        let (piece, look) = link?;
        let link = look.link.clone()?;
        let same = |look: &Look| look.link.as_ref() == Some(&link);
        let mut all = piece.clone();
        for (piece, look) in &pieces {
            if same(look) && piece.start == all.end {
                all.end = piece.end;
            }
        }
        for (piece, look) in pieces.iter().rev() {
            if same(look) && piece.end == all.start {
                all.start = piece.start;
            }
        }
        Some((all, link))
    }

    // ------------------------------------------------------------------------------------------------ typing

    /// Takes over what was typed into the field. `look` is how it looks where that was chosen before. The answer is
    /// where the cursor goes, if the text is no longer what the field shows.
    pub fn follow(&mut self, now: &str, cursor: usize, look: Option<Look>) -> Option<usize> {
        let before = std::mem::take(&mut self.text);
        // The cursor stands behind what is new. What follows it is as it was, and so is what stands before the change.
        let rest = now.len() - cursor.min(now.len());
        let most = rest.min(before.len());
        let same = |ends: usize| before.is_char_boundary(before.len() - ends);
        let mut end = 0;
        while end < most
            && before.as_bytes()[before.len() - 1 - end] == now.as_bytes()[now.len() - 1 - end]
        {
            end += 1;
        }
        while !same(end) {
            end -= 1;
        }
        let most = (before.len() - end).min(now.len() - end);
        let alike = before.bytes().zip(now.bytes()).take(most);
        let mut start = alike.take_while(|(a, b)| a == b).count();
        while !before.is_char_boundary(start) || !now.is_char_boundary(start) {
            start -= 1;
        }
        self.text = before;
        let gone = self.text[start..self.text.len() - end].to_owned();
        let new = now[start..now.len() - end].to_owned();
        let look = look.unwrap_or_else(|| self.look_at(start));
        self.replace(start..start + gone.len(), &new, look);
        debug_assert_eq!(self.text, now);
        if !self.lists {
            return None;
        }
        let cursor = cursor.min(now.len());
        if new == "\n" {
            return self.go_on(cursor);
        }
        self.tidy(&gone, start, cursor)
    }
    /// A new line behind one of a list is part of it, and one behind an empty one ends it.
    fn go_on(&mut self, cursor: usize) -> Option<usize> {
        let line = self.line_at(cursor - 1);
        let (list, long) = sign(&self.text[line.clone()])?;
        if line.len() == long {
            // The empty line and its sign go, and the cursor stands in their place.
            self.replace(line.start..cursor, "", Look::default());
            self.count();
            return Some(line.start);
        }
        // Where the cursor stood before the sign, the line only moved down.
        if cursor - 1 < line.start + long {
            return None;
        }
        let sign = sign_of(list, 1);
        self.replace(cursor..cursor, &sign, Look::default());
        Some(self.count_on(cursor + sign.len()))
    }
    /// Takes away what is left of a sign, and puts back in front what was written before one.
    fn tidy(&mut self, gone: &str, start: usize, mut cursor: usize) -> Option<usize> {
        let was = self.text.clone();
        let line = self.line_at(start);
        let before = self.text[line.start..start].to_owned();
        let is_rest = sign(&format!("{before}{GAP}"))
            .is_some_and(|(_, long)| long == before.len() + GAP.len_utf8());
        if gone.starts_with(GAP) && is_rest {
            self.replace(line.start..start, "", Look::default());
            cursor -= before.len();
        }
        let mut at = 0;
        while let Some(line) = self.lines().get(at).cloned() {
            at += 1;
            let words = &self.text[line.clone()];
            let first = sign(words).map_or(0, |(_, long)| long);
            let Some(gap) = words[first..].find(GAP).map(|gap| gap + first) else {
                continue;
            };
            let from = words[..gap].trim_end_matches('.');
            let from = from.trim_end_matches(|one: char| one.is_ascii_digit() || one == DOT);
            let from = from.len();
            let end = gap + GAP.len_utf8();
            let sign = words[from..end].to_owned();
            let inside = line.start + from..line.start + end;
            self.replace(inside.clone(), "", Look::default());
            if cursor >= inside.end {
                cursor -= sign.len();
            }
            // Of a line that went on behind another, the other's list counts.
            let went_on = gone.contains('\n') && line.start + from == start;
            if first == 0 && !went_on {
                self.replace(line.start..line.start, &sign, Look::default());
                cursor += if cursor >= line.start { sign.len() } else { 0 };
            }
            at -= 1;
        }
        let cursor = self.count_on(cursor);
        (self.text != was).then_some(cursor)
    }

    fn lines(&self) -> Vec<Range<usize>> {
        let mut from = 0;
        let mut found = vec![];
        for line in self.text.split('\n') {
            found.push(from..from + line.len());
            from += line.len() + 1;
        }
        found
    }
    fn line_at(&self, at: usize) -> Range<usize> {
        let start = self.text[..at].rfind('\n').map_or(0, |line| line + 1);
        let end = self.text[at..].find('\n');
        start..end.map_or(self.text.len(), |end| at + end)
    }
    pub fn list_at(&self, at: usize) -> Option<List> {
        sign(&self.text[self.line_at(at)]).map(|(list, _)| list)
    }
    /// Makes the lines of a part a list, or lines again where all of them are one. The answer is what is chosen then.
    pub fn turn(&mut self, part: Range<usize>, list: Option<List>) -> Range<usize> {
        let lines = self.lines().into_iter();
        let lines = lines.filter(|line| line.start <= part.end && part.start <= line.end);
        let lines: Vec<_> = lines.collect();
        let signs = |line: &Range<usize>| sign(&self.text[line.clone()]);
        let is_list = lines
            .iter()
            .all(|line| signs(line).map(|(list, _)| list) == list);
        let list = list.filter(|_| !is_list);
        let mut part = part;
        for line in lines.into_iter().rev() {
            let long = signs_long(&self.text[line.clone()]);
            let sign = list.map(|list| sign_of(list, 1)).unwrap_or_default();
            self.replace(line.start..line.start + long, &sign, Look::default());
            let moved = |at: usize| {
                if at < line.start {
                    return at;
                }
                (at.max(line.start + long) - long) + sign.len()
            };
            part = moved(part.start)..moved(part.end);
        }
        let end = self.count_on(part.end);
        let start = part.start + end - part.end;
        start.min(end)..end
    }
    fn count(&mut self) {
        self.count_on(0);
    }
    /// Counts the lines of each list anew. A place in the text moves with them.
    fn count_on(&mut self, mut at: usize) -> usize {
        let (mut line, mut count) = (0, 0);
        while let Some(place) = self.lines().get(line).cloned() {
            line += 1;
            let Some((List::Numbers, long)) = sign(&self.text[place.clone()]) else {
                count = 0;
                continue;
            };
            count += 1;
            let sign = sign_of(List::Numbers, count);
            if self.text[place.start..place.start + long] != sign {
                self.replace(place.start..place.start + long, &sign, Look::default());
                if at >= place.start + long {
                    at = at + sign.len() - long;
                }
            }
        }
        at
    }
    /// Takes every look, every link and every list from a part.
    pub fn clear(&mut self, part: Range<usize>) -> Range<usize> {
        self.dress(part.clone(), |look| *look = Look::default());
        if self.lists {
            self.turn(part, None)
        } else {
            part
        }
    }
}

fn signs_long(line: &str) -> usize {
    sign(line).map_or(0, |(_, long)| long)
}
fn add(runs: &mut Vec<(usize, Look)>, long: usize, look: Look) {
    match runs.last_mut() {
        _ if long == 0 => {}
        Some((before, same)) if *same == look => *before += long,
        _ => runs.push((long, look)),
    }
}
/// Where a text of UTF-16 units ends in bytes.
fn byte_at(text: &str, units: usize) -> usize {
    let mut before = 0;
    for (at, letter) in text.char_indices() {
        if before >= units {
            return at;
        }
        before += letter.len_utf16();
    }
    text.len()
}
/// A link that leads to a page, as the server takes it.
pub fn safe_link(typed: &str) -> Option<String> {
    let link = typed.trim();
    said::safe(link).then(|| link.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json, to_value};

    fn rich(words: &str, format: serde_json::Value) -> Rich {
        let format: Vec<Line> = from_value(format).unwrap();
        Rich::new(words, Some(&format), true)
    }
    /// Types at a place, or takes `less` bytes away before it, and answers where the cursor then stands.
    fn types(rich: &mut Rich, at: usize, less: usize, words: &str) -> usize {
        let mut now = rich.text.clone();
        now.replace_range(at - less..at, words);
        let cursor = at - less + words.len();
        rich.follow(&now, cursor, None).unwrap_or(cursor)
    }

    #[test]
    fn a_text_comes_back_as_it_was() {
        let format = json!([
            { "runs": [{ "end": 2 }, { "end": 4, "bold": true }] },
            { "list": "ol", "runs": [{ "end": 1, "italic": true, "link": "https://example.org" }] },
            { "list": "ol", "runs": [] },
            { "list": "ul", "runs": [{ "end": 1 }] },
        ]);
        let words = "\u{1f600}\u{4f60}\u{597d}\nx\n\ny";
        let one = rich(words, format.clone());
        assert!(one.text.contains("2.\u{2002}\n\u{2022}\u{2002}y"));
        let (back, lines) = one.said();
        assert_eq!(back, words);
        assert_eq!(to_value(lines).unwrap(), format);
        let plain = Rich::new("1. a\n\u{2022} b", None, true);
        assert_eq!(
            plain.said(),
            ("1. a\n\u{2022} b".into(), None),
            "a person's own signs"
        );
    }
    #[test]
    fn what_is_typed_looks_like_what_it_follows() {
        let mut one = rich(
            "ab",
            json!([{ "runs": [{ "end": 1 }, { "end": 2, "bold": true }] }]),
        );
        types(&mut one, 2, 0, "c");
        assert_eq!(
            one.marks(),
            [(
                1..3,
                Look {
                    bold: true,
                    ..Look::default()
                }
            )]
        );
        types(&mut one, 1, 0, "x");
        assert_eq!(one.marks()[0].0, 2..4);
        types(&mut one, 4, 2, "");
        assert_eq!((one.text.as_str(), one.marks().len()), ("ax", 0));
        let link = json!([{ "runs": [{ "end": 2, "link": "https://a.org" }] }]);
        let mut one = rich("ab", link);
        types(&mut one, 1, 0, "-");
        types(&mut one, 3, 0, "!");
        assert_eq!(one.link_at(1), Some((0..3, "https://a.org".into())));
        assert_eq!(
            one.marks()[0].0,
            0..3,
            "what follows a link is no part of it"
        );
    }
    #[test]
    fn letters_of_several_bytes_are_kept_whole() {
        // Both begin with the same byte.
        let mut one = Rich::new("\u{4f60}", None, true);
        types(&mut one, 3, 3, "\u{4f61}");
        assert_eq!(one.text, "\u{4f61}");
        types(&mut one, 0, 0, "\u{4f60}");
        assert_eq!(one.text, "\u{4f60}\u{4f61}");
    }
    #[test]
    fn a_list_goes_on_and_ends() {
        let mut one = Rich::new("a", None, true);
        assert_eq!(one.turn(1..1, Some(List::Numbers)), 6..6);
        assert_eq!(one.text, "1.\u{2002}a");
        let at = types(&mut one, 6, 0, "\n");
        assert_eq!(
            (one.text.as_str(), at),
            ("1.\u{2002}a\n2.\u{2002}", one.text.len())
        );
        let at = types(&mut one, at, 0, "\n");
        assert_eq!(
            (one.text.as_str(), at),
            ("1.\u{2002}a\n", 7),
            "an empty line ends it"
        );
        let mut one = rich(
            "a\nb",
            json!([{ "list": "ol", "runs": [] }, { "list": "ol", "runs": [] }]),
        );
        types(&mut one, 5, 0, "x\n");
        assert_eq!(one.said().0, "x\na\nb");
        assert_eq!(one.turn(0..one.text.len(), Some(List::Dots)).start, 6);
        assert!(one.text.starts_with('\u{2022}'));
        one.turn(0..one.text.len(), Some(List::Dots));
        assert_eq!(one.said(), ("x\na\nb".into(), None));
    }
    #[test]
    fn a_sign_is_taken_as_a_whole() {
        let dots = json!([{ "list": "ul", "runs": [] }, { "list": "ul", "runs": [] }]);
        let mut one = rich("a\nb", dots);
        assert_eq!(types(&mut one, 6, 3, ""), 0);
        assert_eq!(one.text, "a\n\u{2022}\u{2002}b");
        // The line break before a sign goes, and two lines become one.
        let at = types(&mut one, 2, 1, "");
        assert_eq!((one.text.as_str(), at), ("ab", 1));
        let mut one = rich("a", json!([{ "list": "ul", "runs": [] }]));
        assert_eq!(types(&mut one, 0, 0, "x"), 7);
        assert_eq!(one.said().0, "xa");
        assert_eq!(one.list_at(0), Some(List::Dots), "written before the sign");
    }
    #[test]
    fn a_part_is_cleared() {
        let mut one = rich(
            "ab",
            json!([{ "list": "ul", "runs": [{ "end": 2, "bold": true, "link": "https://a.org" }] }]),
        );
        assert_eq!(one.clear(6..8), 0..2);
        assert_eq!(one.said(), ("ab".into(), None));
        assert!(one.is(&(0..2), |look| !look.bold));
    }
    #[test]
    fn only_links_to_pages_are_taken() {
        assert_eq!(safe_link(" https://a.org "), Some("https://a.org".into()));
        assert_eq!(safe_link("javascript:alert(1)"), None);
        assert_eq!(safe_link("a.org"), None);
    }
}
