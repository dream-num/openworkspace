//! What a cell takes, and how a piece of the grid is copied and pasted: as spreadsheets do it, with tabs between cells
//! and quotes around what has several lines. The page's side is `work-grid.ts`.

use super::model::{Choice, Field, is_computed, is_many, is_number};
use jiff::civil::Date;

/// The most cells one change reaches.
pub const MOST: usize = 500;
/// What stands between the first and the last day of a span.
const BETWEEN: &str = " \u{2013} ";

/// A box of cells, with its edges in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub top: usize,
    pub bottom: usize,
    pub left: usize,
    pub right: usize,
}
impl Area {
    pub fn of((row, column): (usize, usize), (last, end): (usize, usize)) -> Self {
        Self {
            top: row.min(last),
            bottom: row.max(last),
            left: column.min(end),
            right: column.max(end),
        }
    }
    pub fn one(at: (usize, usize)) -> Self {
        Self::of(at, at)
    }
    pub fn has(&self, row: usize, column: usize) -> bool {
        (self.top..=self.bottom).contains(&row) && (self.left..=self.right).contains(&column)
    }
    pub fn high(&self) -> usize {
        self.bottom - self.top + 1
    }
    pub fn wide(&self) -> usize {
        self.right - self.left + 1
    }
    /// The box that has this one and a cell in it.
    pub fn grown(&self, (row, column): (usize, usize)) -> Self {
        Self {
            top: self.top.min(row),
            bottom: self.bottom.max(row),
            left: self.left.min(column),
            right: self.right.max(column),
        }
    }
}

pub fn is_writable(key: &str, field: Option<&Field>) -> bool {
    match field {
        Some(field) => !is_computed(&field.kind),
        None => ["stage", "priority", "parentTask"].contains(&key),
    }
}
/// Whether a cell takes these values.
pub fn is_valid(field: &Field, values: &[String]) -> bool {
    let Some(first) = values.first() else {
        return field.required != Some(true);
    };
    if values
        .iter()
        .any(|one| one.trim().is_empty() || one.chars().count() > 4000)
    {
        return false;
    }
    let day = |text: &str| text.parse::<Date>().ok().filter(|_| text.len() == 10);
    match field.kind.as_str() {
        "date" => day(first).is_some(),
        "range" => {
            let last = values.get(1).and_then(|last| day(last));
            day(first)
                .zip(last)
                .is_some_and(|(first, last)| first <= last)
        }
        kind @ ("number" | "percent" | "currency") => is_number(first, kind),
        "url" => is_address(first),
        _ => true,
    }
}
/// An address of the web: a scheme, and a host after it.
pub fn is_address(text: &str) -> bool {
    let text = text.trim();
    let rest = ["https://", "http://"].iter().find_map(|scheme| {
        let head = text.get(..scheme.len())?;
        head.eq_ignore_ascii_case(scheme)
            .then(|| &text[scheme.len()..])
    });
    let host = rest.and_then(|rest| rest.split(['/', '?', '#']).next());
    host.is_some_and(|host| !host.is_empty() && !host.contains(char::is_whitespace))
}

/// One cell as it goes to the clipboard.
pub fn quoted(text: &str) -> String {
    if text.contains(['\t', '\r', '\n', '"']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}
/// What came from the clipboard, in rows and cells. Nothing where it is more than one change reaches, or a quote never
/// ends.
pub fn parse(text: &str) -> Option<Vec<Vec<String>>> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.strip_suffix('\n').unwrap_or(&text);
    let letters = text.chars().collect::<Vec<_>>();
    let (mut rows, mut cell) = (vec![vec![]], String::new());
    let (mut quoted, mut count, mut at) = (false, 1, 0);
    while at < letters.len() {
        let letter = letters[at];
        if letter == '"' && quoted {
            if letters.get(at + 1) == Some(&'"') {
                cell.push('"');
                at += 1;
            } else {
                quoted = false;
            }
        } else if letter == '"' && cell.is_empty() && letters[at + 1..].contains(&'"') {
            quoted = true;
        } else if !quoted && (letter == '\n' || letter == '\t') {
            count += 1;
            if count > MOST {
                return None;
            }
            rows.last_mut()?.push(std::mem::take(&mut cell));
            if letter == '\n' {
                rows.push(vec![]);
            }
        } else {
            cell.push(letter);
        }
        at += 1;
    }
    if quoted {
        return None;
    }
    rows.last_mut()?.push(cell);
    Some(rows)
}
/// What a cell of this kind holds for these words, or nothing where it cannot hold them.
pub fn read(raw: &str, field: Option<&Field>, options: Option<&[Choice]>) -> Option<Vec<String>> {
    let kind = field.map_or("", |field| field.kind.as_str());
    let apart = |between: &str| raw.split(between).map(str::to_owned).collect();
    let cells: Vec<String> = match kind {
        _ if raw.is_empty() => vec![],
        "range" => apart(BETWEEN),
        _ if is_many(kind) => apart(", "),
        _ => vec![raw.to_owned()],
    };
    if kind == "range" && cells.len() > 2 {
        return None;
    }
    let Some(options) = options else {
        return field
            .is_none_or(|field| is_valid(field, &cells))
            .then_some(cells);
    };
    if cells.is_empty() && field.is_some_and(|field| field.required == Some(true)) {
        return None;
    }
    let mut values = vec![];
    for cell in &cells {
        let mut found = options
            .iter()
            .filter(|one| one.name == *cell || one.id == *cell);
        let one = found.next().filter(|one| !values.contains(&one.id))?;
        if found.next().is_some() {
            return None;
        }
        values.push(one.id.clone());
    }
    Some(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(kind: &str) -> Field {
        Field {
            kind: kind.into(),
            ..Field::default()
        }
    }
    fn choice(id: &str, name: &str) -> Choice {
        Choice {
            id: id.into(),
            name: name.into(),
            color: "slate".into(),
        }
    }
    fn some(values: &[&str]) -> Vec<String> {
        values.iter().map(|one| (*one).to_owned()).collect()
    }

    #[test]
    fn a_quoted_cell_keeps_its_lines_and_quotes() {
        let rows = vec![some(&["Two\nlines", "a \"b\""]), some(&["", "last"])];
        let text = rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|one| quoted(one))
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\r\n");
        assert_eq!(parse(&text), Some(rows));
        assert_eq!(parse("\"open"), Some(vec![some(&["\"open"])]));
        assert_eq!(parse("\"a\"\"b"), None);
        assert_eq!(parse(&"\t".repeat(MOST)), None);
        assert!(parse(&"\t".repeat(MOST - 1)).is_some());
    }

    #[test]
    fn a_cell_takes_what_its_kind_allows() {
        let takes = |kind: &str, values: &[&str]| is_valid(&field(kind), &some(values));
        assert!(takes("percent", &["100"]) && !takes("percent", &["100.1"]));
        assert!(
            takes("number", &["-.5"]) && !takes("number", &["1e3"]) && !takes("number", &["."])
        );
        assert!(takes("range", &["2026-01-01", "2026-01-02"]));
        assert!(!takes("range", &["2026-01-02", "2026-01-01"]) && !takes("range", &["2026-01-02"]));
        assert!(takes("url", &["https://example.com/a?b"]) && !takes("url", &["example.com"]));
        assert!(!takes("url", &["ftp://example.com"]) && !takes("date", &["2026-02-30"]));
        assert!(takes("text", &[]));
        let needed = Field {
            required: Some(true),
            ..field("text")
        };
        assert!(!is_valid(&needed, &[]));
    }

    #[test]
    fn a_choice_is_read_by_its_one_name() {
        let options = [choice("a", "Low"), choice("b", "High"), choice("c", "High")];
        let one = |raw: &str| read(raw, Some(&field("single")), Some(&options));
        assert_eq!(one("Low"), Some(some(&["a"])));
        assert_eq!(one("High"), None);
        assert_eq!(one("c"), Some(some(&["c"])));
        assert_eq!(one(""), Some(vec![]));
        let many = |raw: &str| read(raw, Some(&field("multiple")), Some(&options));
        assert_eq!(many("Low, b"), Some(some(&["a", "b"])));
        assert_eq!(many("Low, Low"), None);
        let span = read(
            "2026-01-01 \u{2013} 2026-01-03",
            Some(&field("range")),
            None,
        );
        assert_eq!(span, Some(some(&["2026-01-01", "2026-01-03"])));
    }

    #[test]
    fn writing_reaches_what_is_not_reckoned() {
        assert!(is_writable("stage", None) && !is_writable("owner", None));
        assert!(is_writable("x", Some(&field("text"))));
        assert!(!is_writable("x", Some(&field("rollup"))));
    }
}
