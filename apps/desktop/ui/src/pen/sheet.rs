//! What is written, apart from any field: its words, and how each letter of them looks.

use gpui::SharedString;
use std::ops::Range;

/// What a line of a list with dots begins with. A number and what follows it is the sign of a line of the other kind.
const DOT: &str = "\u{2022} ";

/// How letters look.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub heading: bool,
    pub to: Option<To>,
}
/// Where letters lead.
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    Link(SharedString),
    /// The id of somebody who is named with `@`.
    Person(SharedString),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Bold,
    Italic,
    Underline,
}
impl Look {
    pub fn has(&self, mark: Mark) -> bool {
        match mark {
            Mark::Bold => self.bold,
            Mark::Italic => self.italic,
            Mark::Underline => self.underline,
        }
    }
    fn set(&mut self, mark: Mark, on: bool) {
        match mark {
            Mark::Bold => self.bold = on,
            Mark::Italic => self.italic = on,
            Mark::Underline => self.underline = on,
        }
    }
    pub fn turned(mut self, mark: Mark) -> Self {
        let on = !self.has(mark);
        self.set(mark, on);
        self
    }
    fn plain(&self) -> Self {
        Self {
            to: self.to.clone(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Dots,
    Numbers,
}

/// A line as it is kept, without the sign of its list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub list: Option<List>,
    pub runs: Vec<(String, Look)>,
}
impl Line {
    pub fn is_heading(&self) -> bool {
        self.runs.first().is_some_and(|(_, look)| look.heading)
    }
}

/// How long the sign is that a line begins with, and of which list.
fn sign_of(line: &str) -> Option<(usize, List)> {
    if line.starts_with(DOT) {
        return Some((DOT.len(), List::Dots));
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let counts = (1..=6).contains(&digits) && line[digits..].starts_with(". ");
    counts.then_some((digits + 2, List::Numbers))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub text: String,
    /// One for each byte of the text.
    looks: Vec<Look>,
}

impl Sheet {
    pub fn of(lines: &[Line]) -> Self {
        let mut sheet = Self::default();
        let mut number = 0;
        for (at, line) in lines.iter().enumerate() {
            if at > 0 {
                sheet.push("\n", &Look::default());
            }
            let sign = match line.list {
                Some(List::Dots) => DOT.to_owned(),
                Some(List::Numbers) => format!("{}. ", number + 1),
                None => String::new(),
            };
            number = match line.list {
                Some(List::Numbers) => number + 1,
                _ => 0,
            };
            sheet.push(&sign, &Look::default());
            for (words, look) in &line.runs {
                sheet.push(words, look);
            }
        }
        sheet
    }
    fn push(&mut self, words: &str, look: &Look) {
        self.text.push_str(words);
        self.looks.resize(self.text.len(), look.clone());
    }

    pub fn lines(&self) -> Vec<Line> {
        let mut start = 0;
        let lines = self.text.split('\n').map(|line| {
            let sign = sign_of(line);
            let from = start + sign.map_or(0, |(long, _)| long);
            let end = start + line.len();
            start = end + 1;
            let runs = self.stretches(from..end);
            Line {
                list: sign.map(|(_, list)| list),
                runs: runs
                    .into_iter()
                    .map(|(place, look)| (self.text[place].to_owned(), look))
                    .collect(),
            }
        });
        lines.collect()
    }
    fn stretches(&self, place: Range<usize>) -> Vec<(Range<usize>, Look)> {
        let mut out: Vec<(Range<usize>, Look)> = vec![];
        for at in place {
            match out.last_mut() {
                Some((place, look)) if *look == self.looks[at] => place.end += 1,
                _ => out.push((at..at + 1, self.looks[at].clone())),
            }
        }
        out
    }
    /// The parts of the text that look like more than words.
    pub fn runs(&self) -> Vec<(Range<usize>, Look)> {
        let mut runs = self.stretches(0..self.text.len());
        runs.retain(|(_, look)| *look != Look::default());
        runs
    }

    fn look_of(&self, at: usize) -> Look {
        self.looks.get(at).cloned().unwrap_or_default()
    }
    /// How what is selected looks, or what is typed there.
    pub fn look_at(&self, chosen: &Range<usize>) -> Look {
        let Range { start, end } = *chosen;
        if start < end {
            return self.look_of(start);
        }
        let row = self.row(start);
        if start <= row.start {
            let mut look = self.look_of(row.start);
            look.to = None;
            return if row.is_empty() {
                Look::default()
            } else {
                look
            };
        }
        let mut look = self.look_of(start - 1);
        // Behind a link one writes on without it, and nobody's name goes on.
        let inside = matches!(look.to, Some(To::Link(_)))
            && end < row.end
            && look.to == self.look_of(end).to;
        if !inside {
            look.to = None;
        }
        look
    }
    /// The words of the line that a place stands in, without the sign of its list.
    fn row(&self, at: usize) -> Range<usize> {
        let start = self.text[..at].rfind('\n').map_or(0, |at| at + 1);
        let end = self.text[at..]
            .find('\n')
            .map_or(self.text.len(), |by| at + by);
        let sign = sign_of(&self.text[start..end]).map_or(0, |(long, _)| long);
        start + sign..end
    }
    fn begin(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |at| at + 1)
    }
    pub fn list_at(&self, at: usize) -> Option<List> {
        let line = &self.text[self.begin(at)..self.row(at).end];
        sign_of(line).map(|(_, list)| list)
    }
    /// The words of each line that something of is selected.
    fn rows(&self, chosen: &Range<usize>) -> Vec<Range<usize>> {
        let mut rows = vec![self.row(chosen.start)];
        while rows.last().is_some_and(|row| row.end + 1 < chosen.end) {
            let next = rows.last().map_or(0, |row| row.end + 1);
            rows.push(self.row(next));
        }
        rows
    }

    pub fn replace(&mut self, place: Range<usize>, words: &str, look: &Look) {
        self.text.replace_range(place.clone(), words);
        let looks = vec![look.clone(); words.len()];
        self.looks.splice(place, looks);
        self.count();
    }
    /// Numbers the lines of each list anew, whose signs may be longer or shorter by it.
    fn count(&mut self) {
        let (mut start, mut number) = (0, 0);
        while start <= self.text.len() {
            let line = self.text[start..].split('\n').next().unwrap_or_default();
            let mut long = line.len();
            match sign_of(line) {
                Some((sign, List::Numbers)) => {
                    // A list may begin with any number, and counts on from it.
                    let own = line[..sign - 2].parse().unwrap_or(1);
                    number = if number == 0 { own } else { number + 1 };
                    if own != number {
                        let counted = format!("{number}. ");
                        long = long - sign + counted.len();
                        self.text.replace_range(start..start + sign, &counted);
                        let plain = vec![Look::default(); counted.len()];
                        self.looks.splice(start..start + sign, plain);
                    }
                }
                _ => number = 0,
            }
            start += long + 1;
        }
    }

    /// Follows what was typed into the field: `cursor` is where it stands behind that, which says which of several same
    /// letters is the new one. Answers what of the text was replaced, and how long what stands there now is.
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
        let words = now[start..now.len() - end].to_owned();
        let look = look.unwrap_or_else(|| self.look_at(&place));
        self.text.replace_range(place.clone(), &words);
        self.looks.splice(place.clone(), vec![look; words.len()]);
        (place, words.len())
    }

    /// Gives what is selected a mark, or takes it away where all of it has it.
    pub fn turn(&mut self, chosen: &Range<usize>, mark: Mark) {
        let mut words = self.text[chosen.clone()].char_indices();
        let has = |(at, letter): (usize, char)| {
            letter.is_whitespace() || self.looks[chosen.start + at].has(mark)
        };
        let all = words.all(has);
        for look in &mut self.looks[chosen.clone()] {
            look.set(mark, !all);
        }
    }
    /// Makes the lines headings, or lines again where all of them are. Answers how what is typed next looks where a
    /// line has no letter yet that says it.
    pub fn turn_heading(&mut self, chosen: &Range<usize>) -> Option<Look> {
        let rows = self.rows(chosen);
        let has = |row: &Range<usize>| self.look_of(row.start).heading;
        let mut written = rows.iter().filter(|row| !row.is_empty()).peekable();
        if written.peek().is_none() {
            return Some(Look {
                heading: true,
                ..Look::default()
            });
        }
        let on = !written.all(has);
        for row in rows {
            for look in &mut self.looks[row] {
                look.heading = on;
            }
        }
        None
    }
    /// Takes every look away but where the letters lead.
    pub fn clear(&mut self, chosen: &Range<usize>) {
        for look in &mut self.looks[chosen.clone()] {
            *look = look.plain();
        }
        for row in self.rows(chosen) {
            for look in &mut self.looks[row] {
                look.heading = false;
            }
        }
    }
    pub fn lead(&mut self, place: Range<usize>, to: Option<To>) {
        for look in &mut self.looks[place] {
            look.to = to.clone();
        }
    }
    pub fn unlink(&mut self, place: Range<usize>) {
        for look in &mut self.looks[place] {
            if matches!(look.to, Some(To::Link(_))) {
                look.to = None;
            }
        }
    }
    /// The whole of the link that a place stands in.
    pub fn link_at(&self, at: usize) -> Option<(Range<usize>, SharedString)> {
        let runs = self.runs().into_iter();
        let mut found: Option<(Range<usize>, SharedString)> = None;
        for (place, look) in runs {
            let Some(To::Link(address)) = look.to else {
                continue;
            };
            match &mut found {
                Some((whole, known)) if whole.end == place.start && *known == address => {
                    whole.end = place.end;
                }
                Some((whole, _)) if whole.contains(&at) || whole.end == at => break,
                _ => found = Some((place, address)),
            }
        }
        found.filter(|(whole, _)| whole.contains(&at) || whole.end == at)
    }

    /// Makes the lines a list, or lines again where all of them are of it. Answers what is selected then.
    pub fn turn_list(&mut self, chosen: Range<usize>, list: List) -> Range<usize> {
        let starts: Vec<_> = self
            .rows(&chosen)
            .iter()
            .map(|row| self.begin(row.start))
            .collect();
        let all = starts
            .iter()
            .all(|start| self.list_at(*start) == Some(list));
        let (mut from, mut to) = (chosen.start, chosen.end);
        // From the last on, so that the places of those before it stay.
        for start in starts.into_iter().rev() {
            let old = self.row(start).start.max(start) - start;
            let sign = match list {
                _ if all => "",
                List::Dots => DOT,
                List::Numbers => "1. ",
            };
            let moved = |at: usize| match at >= start + old {
                true => at - old + sign.len(),
                false if at > start => start + sign.len(),
                false => at,
            };
            (from, to) = (moved(from), moved(to));
            self.text.replace_range(start..start + old, sign);
            let plain = vec![Look::default(); sign.len()];
            self.looks.splice(start..start + old, plain);
        }
        let (before, end) = (self.text.len(), self.text.len() - to);
        self.count();
        let grown = self.text.len() as isize - before as isize;
        let to = self.text.len().saturating_sub(end);
        let from = if from == chosen.end { to } else { from };
        from.min(to)..to.max(from.saturating_add_signed(grown.min(0)))
    }

    /// Begins a new line in the place of what is selected. A list goes on in it, and an empty line of one ends it.
    /// Answers where the cursor is then.
    pub fn break_line(&mut self, chosen: Range<usize>) -> usize {
        let (begin, row) = (self.begin(chosen.start), self.row(chosen.start));
        let list = self.list_at(chosen.start);
        if list.is_some() && row.is_empty() {
            self.replace(begin..row.end, "", &Look::default());
            return begin;
        }
        let sign = match list.filter(|_| chosen.start >= row.start) {
            Some(List::Dots) => format!("\n{DOT}"),
            // It counts itself by the line above.
            Some(List::Numbers) => "\n1. ".to_owned(),
            None => "\n".to_owned(),
        };
        self.replace(chosen.clone(), &sign, &Look::default());
        let line = chosen.start + 1;
        self.row(line).start.max(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bold() -> Look {
        Look {
            bold: true,
            ..Look::default()
        }
    }
    fn sheet(text: &str) -> Sheet {
        let mut sheet = Sheet::default();
        sheet.push(text, &Look::default());
        sheet
    }

    #[test]
    fn lines_are_read_back_as_they_were() {
        let line = |list, runs: &[(&str, Look)]| Line {
            list,
            runs: runs
                .iter()
                .map(|(words, look)| ((*words).to_owned(), look.clone()))
                .collect(),
        };
        let lines = [
            line(None, &[("Two ", Look::default()), ("words", bold())]),
            line(Some(List::Numbers), &[("one", Look::default())]),
            line(Some(List::Numbers), &[("two", Look::default())]),
            line(Some(List::Dots), &[]),
            line(None, &[]),
        ];
        let sheet = Sheet::of(&lines);
        assert_eq!(sheet.text, "Two words\n1. one\n2. two\n\u{2022} \n");
        assert_eq!(sheet.lines(), lines);
    }

    #[test]
    fn what_is_typed_looks_like_what_is_before_it() {
        let mut sheet = sheet("a word");
        sheet.turn(&(2..6), Mark::Bold);
        sheet.follow("a words", 7, None);
        assert_eq!(sheet.runs(), [(2..7, bold())]);
        // The same letter again: the cursor says which is new.
        sheet.follow("aa words", 2, None);
        assert_eq!(sheet.runs(), [(3..8, bold())]);
        sheet.turn(&(0..8), Mark::Bold);
        sheet.turn(&(0..8), Mark::Bold);
        assert!(sheet.runs().is_empty());
        sheet.follow("aa words!", 9, Some(bold()));
        assert_eq!(sheet.runs(), [(8..9, bold())]);
    }

    #[test]
    fn a_list_goes_on_and_counts() {
        let mut sheet = sheet("one\ntwo");
        assert_eq!(sheet.turn_list(0..7, List::Numbers), 3..13);
        assert_eq!(sheet.text, "1. one\n2. two");
        let at = sheet.break_line(6..6);
        assert_eq!(sheet.text, "1. one\n2. \n3. two");
        assert_eq!(at, 10);
        // An empty line of it is the end of it, and those behind count on from their own beginning.
        assert_eq!(sheet.break_line(at..at), 7);
        assert_eq!(sheet.text, "1. one\n\n3. two");
        let mut sheet = super::tests::sheet("\u{2022} one\n\u{2022} two");
        let end = sheet.text.len();
        assert_eq!(sheet.turn_list(0..end, List::Dots), 0..7);
        assert_eq!(sheet.text, "one\ntwo");
        assert_eq!(sheet.turn_list(1..1, List::Dots), 5..5);
        assert_eq!(sheet.list_at(5), Some(List::Dots));
        assert_eq!(sheet.list_at(sheet.text.len()), None);
    }

    #[test]
    fn a_heading_is_a_whole_line_and_the_next_is_none() {
        let mut sheet = sheet("Title\nmore");
        assert_eq!(sheet.turn_heading(&(2..2)), None);
        assert!(sheet.lines()[0].is_heading() && !sheet.lines()[1].is_heading());
        let at = sheet.break_line(5..5);
        assert!(!sheet.look_at(&(at..at)).heading);
        sheet.clear(&(1..1));
        assert!(sheet.runs().is_empty());
        let empty = Sheet::default().turn_heading(&(0..0));
        assert!(empty.is_some_and(|look| look.heading));
    }

    #[test]
    fn a_link_is_whole_and_ends_behind_it() {
        let mut sheet = sheet("see the page now");
        let to = To::Link("https://example.com".into());
        sheet.lead(4..12, Some(to));
        sheet.turn(&(8..12), Mark::Bold);
        assert_eq!(sheet.link_at(9).map(|(place, _)| place), Some(4..12));
        assert_eq!(sheet.link_at(2), None);
        assert!(sheet.look_at(&(12..12)).to.is_none());
        assert!(sheet.look_at(&(6..6)).to.is_some());
    }
}
