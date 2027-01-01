//! A message while it is written: its words as they are read, and how each of them looks. The signs that are sent for a
//! look are never seen. This is `modules/chat/client/rich-draft.ts` and `rich-lines.ts` in Rust, and
//! `rich-cases.json` beside them holds both to the same results.

use crate::{
    draft::{ALL, Pick},
    text::{self, Kind, Mark, Named, Part, is_space, stretches},
};
use std::ops::Range;

mod paste;
pub(crate) use paste::MAX_HTML;

/// How a letter looks. The marks stand in the order in which they lie around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Bold, italic, struck through, underlined and one color at most.
    marks: [Option<Mark>; 5],
    /// It stands in a block of code, where nothing else is a mark.
    pub block: bool,
}
impl Look {
    pub const BLOCK: Self = Self {
        marks: [None; 5],
        block: true,
    };

    pub fn marks(&self) -> impl Iterator<Item = Mark> + use<> {
        self.marks.into_iter().flatten()
    }
    pub fn has(&self, mark: Mark) -> bool {
        self.marks().any(|known| known == mark)
    }
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
    /// What stands in code is read as it is typed.
    pub fn is_code(&self) -> bool {
        self.block || self.has(Mark::Code)
    }
    pub fn without(self, mark: Mark) -> Self {
        let is_color = |mark| matches!(mark, Mark::Color(_));
        let other = |known: &Mark| *known != mark && !(is_color(*known) && is_color(mark));
        Self::of(self.marks().filter(other), self.block)
    }
    /// Code has no other look beside it, and there is one color at a time.
    pub fn with(self, mark: Mark) -> Self {
        if self.block {
            return self;
        }
        if mark == Mark::Code {
            return Self::of([mark], false);
        }
        let rest = self.without(mark).without(Mark::Code);
        Self::of(rest.marks().chain([mark]), false)
    }
    pub fn turned(self, mark: Mark) -> Self {
        match self.has(mark) {
            true => self.without(mark),
            false => self.with(mark),
        }
    }
    fn of(marks: impl IntoIterator<Item = Mark>, block: bool) -> Self {
        let mut look = Self {
            block,
            ..Default::default()
        };
        for (place, mark) in look.marks.iter_mut().zip(marks) {
            *place = Some(mark);
        }
        look
    }
}

/// What a line begins with, or that it is one of a block of code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Bullet,
    Number,
    Quote,
    Block,
}

/// A line of the text: where it is, what it is, and how long the sign is that says so.
#[derive(Clone, Copy)]
struct Row {
    start: usize,
    end: usize,
    kind: Option<Line>,
    sign: usize,
}

/// Something in the text that is drawn as one thing of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Bullet,
    Quote,
    Link,
    Emoji,
}

/// What is being written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looks {
    pub text: String,
    /// One for each byte of the text.
    looks: Vec<Look>,
    pub picks: Vec<Pick>,
}

/// What a text is sent as, and at which byte of that each byte of the text went, with its end behind them.
pub struct Sent {
    pub text: String,
    pub picks: Vec<Pick>,
    places: Vec<usize>,
}

impl Looks {
    /// Keep one look for each UTF-8 byte, including for words imported from the clipboard.
    pub(crate) fn append(&mut self, value: &str, look: Look) {
        self.text.push_str(value);
        self.looks.resize(self.text.len(), look);
    }

    fn plain(text: &str, picks: &[Pick]) -> (Self, Vec<usize>) {
        let looks = Self {
            text: text.to_owned(),
            looks: vec![Look::default(); text.len()],
            picks: picks.to_vec(),
        };
        (looks, (0..text.len()).collect())
    }

    /// What a message that is written with its signs looks like.
    pub fn read(source: &str, picks: &[Pick]) -> Self {
        Self::placed(source, picks).0
    }
    /// The same, and from which byte of the source each byte of the text is.
    fn placed(source: &str, picks: &[Pick]) -> (Self, Vec<usize>) {
        if crate::markdown::source(source) {
            return Self::plain(source, picks);
        }
        let stretches = stretches(source);
        // A message may leave a block of code open, or empty. In the field its signs stay until there is something in
        // it and it is closed.
        let is_code = |stretch: &&text::Stretch| stretch.kind == Kind::Code;
        let blocks = stretches.iter().filter(is_code).count();
        let fences = source.split('\n');
        let fences = fences.filter(|line| line.trim_matches(is_space) == "```");
        let empty = stretches.iter().filter(is_code);
        if fences.count() != blocks * 2 || empty.into_iter().any(|block| block.body.is_empty()) {
            return Self::plain(source, picks);
        }
        let named = picks.iter().filter(|pick| pick.id != ALL);
        let named = named.filter_map(|pick| {
            let (kind, id) = pick.id.split_once(':')?;
            Some(Named {
                place: pick.start..pick.start + pick.length,
                kind: kind.to_owned(),
                id: id.to_owned(),
            })
        });
        let named: Vec<_> = named.collect();
        let mut out = Self::default();
        let mut places: Vec<usize> = vec![];
        let mut push = |place: Range<usize>, look: Look, out: &mut Self| {
            out.text.push_str(&source[place.clone()]);
            out.looks.extend(place.clone().map(|_| look));
            places.extend(place);
        };
        for (at, stretch) in stretches.iter().enumerate() {
            if at > 0 {
                // The line break before this stretch, or before the fence that opens it.
                let mut from = stretch.sign.start - 1;
                if stretch.kind == Kind::Code {
                    from = source[..from].rfind('\n').unwrap_or(from);
                }
                push(from..from + 1, Look::default(), &mut out);
            }
            push(stretch.sign.clone(), Look::default(), &mut out);
            let body = stretch.body.clone();
            if stretch.kind == Kind::Code {
                push(body, Look::BLOCK, &mut out);
                continue;
            }
            let start = body.start;
            let mut look = vec![Look::default()];
            text::parts(&source[body], start, &named, &mut |part| {
                let here = look.last().copied().unwrap_or_default();
                let moved = |place: Range<usize>| start + place.start..start + place.end;
                match part {
                    Part::Words(place) | Part::Piece(place, _) => {
                        push(moved(place), here, &mut out)
                    }
                    Part::Code(place) => push(moved(place), here.with(Mark::Code), &mut out),
                    Part::Opens(mark) => look.push(here.with(mark)),
                    Part::Closes => _ = look.pop(),
                }
            });
        }
        for pick in picks {
            // A name that a sign went through is none any more, and code names nobody.
            let Ok(start) = places.binary_search(&pick.start) else {
                continue;
            };
            let end = start + pick.length;
            let whole =
                pick.length > 0 && places.get(end - 1) == Some(&(pick.start + pick.length - 1));
            if whole && !out.looks[start].is_code() {
                out.picks.push(Pick {
                    start,
                    ..pick.clone()
                });
            }
        }
        (out, places)
    }

    /// The text as it is sent.
    pub fn sent(&self) -> Sent {
        let text = &self.text;
        let mut looks = self.looks.clone();
        whole_blocks(text, &mut looks);
        let markdown = looks.iter().any(|look| !look.is_plain()) && crate::markdown::source(text);
        let mut out = String::new();
        let mut places = Vec::with_capacity(text.len() + 1);
        let bytes = text.as_bytes();
        let mut at = 0;
        while at < text.len() {
            let look = looks[at];
            let mut end = at + 1;
            while end < text.len()
                && looks[end] == look
                && (look.block || (bytes[at] != b'\n' && bytes[end] != b'\n'))
            {
                end += 1;
            }
            // Marks lie close around words, never around the space beside them or the sign of a line.
            let mut words = at..end;
            let (mut open, mut close) = (String::new(), String::new());
            if look.block {
                open.push_str("```\n");
                close.push_str("\n```");
            } else {
                if at == 0 || bytes[at - 1] == b'\n' {
                    words.start = (at + self.sign_at(at)).min(end);
                }
                let part = &text[words.clone()];
                words.start += part.len() - part.trim_start_matches(is_space).len();
                let part = &text[words.clone()];
                words.end = words.start + part.trim_end_matches(is_space).len();
                if !words.is_empty() {
                    let alone = look.marks().count() == 1;
                    for mark in look.marks() {
                        if markdown {
                            if let Some(signs) = crate::markdown::signs(mark) {
                                open.push_str(signs);
                                close.insert_str(0, signs);
                            }
                            continue;
                        }
                        let (opens, closes) = text::written_with(text, &words, mark, alone);
                        open.push_str(opens);
                        close.insert_str(0, closes);
                    }
                }
            }
            for (at, byte) in text[at..end]
                .char_indices()
                .map(|(by, letter)| (at + by, letter))
            {
                if at == words.start {
                    out.push_str(&open);
                }
                if at == words.end {
                    out.push_str(&close);
                }
                places.extend(out.len()..out.len() + byte.len_utf8());
                out.push(byte);
            }
            if words.end == end {
                out.push_str(&close);
            }
            at = end;
        }
        places.push(out.len());
        let picks = self.picks.iter().filter_map(|pick| {
            let place = pick.start..pick.start + pick.length;
            let looks = looks.get(place.clone())?;
            if looks.iter().any(Look::is_code) || crate::markdown::in_fence(&text[..pick.start]) {
                return None;
            }
            let start = places[pick.start];
            let kept = out.get(start..start + pick.length) == Some(&text[place]);
            kept.then(|| Pick {
                start,
                ..pick.clone()
            })
        });
        let picks = picks.collect();
        Sent {
            text: out,
            picks,
            places,
        }
    }

    /// The same text as it is read once it is sent, with where a selection in it is then. A sign that somebody typed
    /// around words is gone by that, and the words look as it says.
    pub fn settled(&self, chosen: &Range<usize>) -> (Self, Range<usize>, Sent) {
        let sent = self.sent();
        let (read, places) = Self::placed(&sent.text, &sent.picks);
        let moved = |at: usize| {
            let source = sent.places[at.min(self.text.len())];
            places.partition_point(|place| *place < source)
        };
        let chosen = moved(chosen.start)..moved(chosen.end);
        (read, chosen, sent)
    }

    /// Whether anything in it looks like more than words, so that a line break is a part of writing it.
    pub fn is_styled(&self) -> bool {
        self.looks.iter().any(|look| !look.is_plain())
            || self
                .text
                .split('\n')
                .any(|line| line.starts_with('>') || text::item(line).is_some())
            || !text::named_links(&self.text).is_empty()
    }

    /// How what is selected looks, or what is typed there. An empty line below code belongs to the code.
    pub fn look_at(&self, chosen: &Range<usize>) -> Look {
        let Range { start, end } = *chosen;
        let bytes = self.text.as_bytes();
        let above = start.checked_sub(1);
        if let Some(last) = above
            && start == end
            && bytes[last] != b'\n'
        {
            return self.looks[last];
        }
        let empty = bytes.get(start).is_none_or(|byte| *byte == b'\n');
        if empty && above.is_some_and(|above| self.looks[above].block) {
            return Look::BLOCK;
        }
        self.look_of(start)
    }
    /// The stretches of the text that look the same, but for those that have no look.
    pub fn runs(&self) -> Vec<(Range<usize>, Look)> {
        let mut out: Vec<(Range<usize>, Look)> = vec![];
        for (at, look) in self.looks.iter().enumerate() {
            match out.last_mut() {
                Some((place, last)) if place.end == at && last == look => place.end += 1,
                _ if look.is_plain() => {}
                _ => out.push((at..at + 1, *look)),
            }
        }
        out
    }
    pub fn look_of(&self, at: usize) -> Look {
        self.looks.get(at).copied().unwrap_or_default()
    }

    /// What is drawn in place of the letters that say it.
    pub fn drawn(&self) -> Vec<(Range<usize>, Drawn)> {
        if crate::markdown::source(&self.text) {
            return Vec::new();
        }
        let mut out = vec![];
        let mut start = 0;
        for line in self.text.split('\n') {
            if !self.look_of(start).is_code() {
                let quote =
                    usize::from(line.starts_with('>')) + usize::from(line.starts_with("> "));
                if quote > 0 {
                    out.push((start..start + quote, Drawn::Quote));
                } else if line.starts_with("- ") || line.starts_with("* ") {
                    out.push((start..start + 2, Drawn::Bullet));
                }
            }
            start += line.len() + 1;
        }
        let links = text::named_links(&self.text).into_iter();
        let links: Vec<_> = links
            .map(|(place, ..)| place)
            .filter(|place| !self.look_of(place.start).is_code())
            .collect();
        let pictures = crate::stickers::all_within(&self.text).into_iter();
        let pictures = pictures.map(|(place, _)| place).filter(|place| {
            let inside = |link: &Range<usize>| link.start < place.end && place.start < link.end;
            !self.look_of(place.start).is_code() && !links.iter().any(inside)
        });
        out.extend(pictures.map(|place| (place, Drawn::Emoji)));
        out.extend(links.iter().cloned().map(|place| (place, Drawn::Link)));
        out.sort_by_key(|(place, _)| place.start);
        out
    }

    /// Writes something in the place of something else.
    pub fn replace(&mut self, place: Range<usize>, words: &str, look: Look) {
        self.replace_as(place, words, vec![look; words.len()]);
    }
    fn replace_as(&mut self, place: Range<usize>, words: &str, looks: Vec<Look>) {
        self.text.replace_range(place.clone(), words);
        self.looks.splice(place.clone(), looks);
        // A name stays one as long as nothing is written into it.
        self.picks
            .retain(|pick| pick.start + pick.length <= place.start || pick.start >= place.end);
        for pick in &mut self.picks {
            if pick.start >= place.end {
                pick.start = pick.start - place.len() + words.len();
            }
        }
    }
    /// What stands at a place, with its looks and without the names in it.
    pub fn part(&self, place: &Range<usize>) -> Self {
        Self {
            text: self.text[place.clone()].to_owned(),
            looks: self.looks[place.clone()].to_vec(),
            picks: vec![],
        }
    }
    /// Words that all look the same.
    pub fn of(words: &str, look: Look) -> Self {
        Self {
            text: words.to_owned(),
            looks: vec![look; words.len()],
            picks: vec![],
        }
    }
    /// Puts in what was copied out of another message.
    pub fn put(&mut self, place: Range<usize>, other: &Self) {
        self.replace_as(place, &other.text, other.looks.clone());
    }

    /// Follows what was typed into the field: what of the text was replaced, and what stands there now. `cursor` is
    /// where it stands behind what was typed, which says which of several same letters is the new one.
    pub fn follow(
        &mut self,
        now: &str,
        cursor: usize,
        look: Option<Look>,
    ) -> (Range<usize>, usize) {
        let old = &self.text;
        let after = now.len().saturating_sub(cursor);
        let mut end = 0;
        for (before, letter) in old.chars().rev().zip(now.chars().rev()) {
            if before != letter || end + letter.len_utf8() > after {
                break;
            }
            end += letter.len_utf8();
        }
        let most = old.len().min(now.len()) - end;
        let mut start = 0;
        for (before, letter) in old.chars().zip(now.chars()) {
            if before != letter || start + letter.len_utf8() > most {
                break;
            }
            start += letter.len_utf8();
        }
        let place = start..old.len() - end;
        let words = &now[start..now.len() - end];
        let look = look.unwrap_or_else(|| self.look_at(&place));
        self.replace(place.clone(), words, look);
        (place, words.len())
    }

    /// Gives what is selected a mark, or takes it away where all of it has it.
    pub fn turn(&mut self, chosen: &Range<usize>, mark: Mark) {
        let mut words = self.text[chosen.clone()].char_indices();
        let all =
            words.all(|(at, letter)| is_space(letter) || self.looks[chosen.start + at].has(mark));
        for look in &mut self.looks[chosen.clone()] {
            *look = match all {
                true => look.without(mark),
                false => look.with(mark),
            };
        }
    }

    /// How long the sign is that the line at `start` begins with.
    fn sign_at(&self, start: usize) -> usize {
        let line = self.text[start..].split('\n').next().unwrap_or_default();
        match line.strip_prefix('>') {
            Some(rest) => 1 + usize::from(rest.starts_with(' ')),
            None => text::item(line).map_or(0, |(sign, _)| sign),
        }
    }
    fn row_at(&self, at: usize) -> Row {
        let start = self.text[..at].rfind('\n').map_or(0, |at| at + 1);
        let end = self.text[at..]
            .find('\n')
            .map_or(self.text.len(), |by| at + by);
        let line = &self.text[start..end];
        let block = |at: Option<usize>| at.is_some_and(|at| self.look_of(at).block);
        let (kind, sign) = if block(Some(start)) || (line.is_empty() && block(start.checked_sub(1)))
        {
            (Some(Line::Block), 0)
        } else if line.starts_with('>') {
            (Some(Line::Quote), self.sign_at(start))
        } else {
            match text::item(line) {
                Some((sign, true)) => (Some(Line::Number), sign),
                Some((sign, false)) => (Some(Line::Bullet), sign),
                None => (None, 0),
            }
        };
        Row {
            start,
            end,
            kind,
            sign,
        }
    }
    /// What the line is that a place stands in.
    pub fn line(&self, at: usize) -> Option<Line> {
        self.row_at(at).kind
    }

    /// Counts on in the numbered lines that follow.
    fn count_on(&mut self, after: usize, mut number: u64) {
        let mut from = after;
        while let Some(end) = self.text[from..].find('\n').map(|by| from + by) {
            let row = self.row_at(end + 1);
            if row.kind != Some(Line::Number) {
                break;
            }
            number += 1;
            let sign = &self.text[row.start..row.start + row.sign];
            let counted = numbered(sign, number);
            if counted != sign {
                self.replace(row.start..row.start + row.sign, &counted, Look::default());
            }
            from = row.start;
        }
    }

    /// Begins a new line in the place of what is selected. A list and a quote go on in it, and an empty item ends them.
    /// `soft` breaks the line alone. Answers where the cursor is then.
    pub fn break_line(&mut self, chosen: Range<usize>, soft: bool) -> usize {
        let Range { start, end } = chosen;
        if crate::markdown::source(&self.text) {
            self.replace(start..end, "\n", Look::default());
            return start + 1;
        }
        let row = self.row_at(start);
        let body = row.start + row.sign;
        if row.kind == Some(Line::Block) {
            let empty = start == end && start == row.start && start == row.end;
            let leaves = !soft && empty && start > 0 && self.look_of(start - 1).block;
            let from = start - usize::from(leaves);
            let look = if leaves { Look::default() } else { Look::BLOCK };
            self.replace(from..end, "\n", look);
            return from + 1;
        }
        if soft || row.sign == 0 || start < body {
            self.replace(start..end, "\n", Look::default());
            return start + 1;
        }
        if start == end && self.text[body..row.end].trim_matches(is_space).is_empty() {
            self.replace(row.start..row.end, "", Look::default());
            return row.start;
        }
        let sign = self.text[row.start..body].to_owned();
        let number = (row.kind == Some(Line::Number))
            .then(|| number_in(&sign))
            .flatten();
        let sign = number.map_or(sign.clone(), |number| numbered(&sign, number + 1));
        self.replace(start..end, &format!("\n{sign}"), Look::default());
        let cursor = start + 1 + sign.len();
        if let Some(number) = number {
            self.count_on(cursor, number + 1);
        }
        cursor
    }

    /// Makes whole lines a list, a quote or a block of code, or plain again where all of them are that. Answers the
    /// selection then, and how what is typed next looks where the text cannot say it.
    pub fn turn_lines(&mut self, chosen: Range<usize>, kind: Line) -> (Range<usize>, Option<Look>) {
        let first = self.row_at(chosen.start);
        let mut rows = vec![first];
        let mut last = first;
        while last.end + 1 < chosen.end {
            last = self.row_at(last.end + 1);
            rows.push(last);
        }
        let remove = rows.iter().all(|row| row.kind == Some(kind));
        if kind == Line::Block {
            let (mut from, mut to) = (first.start, last.end);
            while from > 0 && self.looks[from - 1].block {
                from -= 1;
            }
            while to < self.text.len() && self.looks[to].block {
                to += 1;
            }
            let look = if remove { Look::default() } else { Look::BLOCK };
            self.looks[from..to].fill(look);
            return (chosen, (from == to && !remove).then_some(Look::BLOCK));
        }
        let before = first.start.checked_sub(1).map(|at| self.row_at(at));
        let before = before.filter(|row| row.kind == Some(Line::Number));
        let before = before.and_then(|row| number_in(&self.text[row.start..row.start + row.sign]));
        let mut number = before.unwrap_or(0);
        let (mut start, mut end) = (chosen.start, chosen.end);
        let mut shift = 0isize;
        let moved = |at: usize, by: isize| at.saturating_add_signed(by);
        for (nth, row) in rows.iter().enumerate() {
            if row.kind == Some(Line::Block) {
                continue;
            }
            let at = moved(row.start, shift);
            let sign = match kind {
                _ if remove => String::new(),
                Line::Number => {
                    number += 1;
                    format!("{number}. ")
                }
                Line::Quote => "> ".into(),
                Line::Bullet | Line::Block => "- ".into(),
            };
            self.replace(at..at + row.sign, &sign, Look::default());
            let by = sign.len() as isize - row.sign as isize;
            if nth == 0 {
                start = moved(start, by).max(at + sign.len());
            }
            end = moved(end, by).max(at + sign.len());
            shift += by;
        }
        if kind == Line::Number && !remove {
            self.count_on(moved(last.end, shift), number);
        }
        (start..end, None)
    }
}

/// A line is code as a whole, or not at all: that is what the signs around it can say.
fn whole_blocks(text: &str, looks: &mut [Look]) {
    if !looks.iter().any(|look| look.block) {
        return;
    }
    let mut start = 0;
    let mut before: Option<(usize, bool)> = None;
    for line in text.split('\n') {
        let end = start + line.len();
        let follows = before.is_some_and(|(at, _)| looks[at].block);
        let block = if line.is_empty() {
            follows
        } else {
            looks[start].block
        };
        for look in &mut looks[start..end] {
            *look = match (block, look.block) {
                (true, false) => Look::BLOCK,
                (false, true) => Look::default(),
                _ => *look,
            };
        }
        // A line break is code between two lines of it.
        if let Some((at, above)) = before
            && looks[at].block
            && !(above && block)
        {
            looks[at] = Look::default();
        }
        before = Some((end, block));
        start = end + 1;
    }
}

fn number_in(sign: &str) -> Option<u64> {
    let digits = sign.trim_start_matches(is_space);
    let digits = &digits[..digits.bytes().take_while(u8::is_ascii_digit).count()];
    // What a script counts exactly, so that the page and the client number alike.
    digits.parse().ok().filter(|number| *number < 1 << 53)
}
fn numbered(sign: &str, number: u64) -> String {
    let start = sign.len() - sign.trim_start_matches(is_space).len();
    let digits = sign[start..].bytes().take_while(u8::is_ascii_digit).count();
    format!("{}{number}{}", &sign[..start], &sign[start + digits..])
}

#[cfg(test)]
mod tests;
