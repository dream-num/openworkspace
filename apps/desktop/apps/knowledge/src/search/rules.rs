//! What a search is narrowed by, what one filter does to the others, and what they leave of what was found: the page's
//! `platform/client-core/src/search-filters.ts` and the rules of `SearchBody` in `knowledge.tsx`.

use super::files::{File, Files};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use ows_ui::passage::{FILE, Passage};
use serde_json::{Value, json};
use std::collections::HashSet;

/// The sources of one page, and the most an answer is drawn from.
pub const PAGE: usize = 12;
/// The most of a page where only some files count: which ones is seen here, so that little of it may be left.
pub const FULL: usize = 100;
/// The longest text the workspace searches for.
const LONGEST: usize = 2000;

pub const DATES: [&str; 5] = ["any", "today", "week", "month", "custom"];
/// The parts of a document that can be searched alone.
pub const FIELDS: [&str; 6] = [
    "body",
    "formula",
    "chart",
    "namedRange",
    "comment",
    "record",
];
pub const LOCATIONS: [&str; 3] = ["my-files", "shared-with-me", "shared-drives"];

#[derive(Clone, Debug, PartialEq)]
pub struct Filters {
    /// The type of resource, `chat.message`, or empty for all.
    pub source: String,
    pub field: String,
    /// The id of a person, or an address.
    pub person: String,
    pub date: String,
    /// Days of one's own, both of which count.
    pub from: Option<Date>,
    pub through: Option<Date>,
    /// What only Drive can answer: the type of a file, where it is, whose it is (`me`, `-me` for all others, or an id),
    /// and whether it has a star.
    pub kind: String,
    pub location: String,
    pub owner: String,
    pub starred: bool,
    pub names_only: bool,
}
impl Default for Filters {
    fn default() -> Self {
        Self {
            source: String::new(),
            field: String::new(),
            person: String::new(),
            date: DATES[0].to_owned(),
            from: None,
            through: None,
            kind: String::new(),
            location: String::new(),
            owner: String::new(),
            starred: false,
            names_only: false,
        }
    }
}

/// One filter that is set to something else. An empty text takes it away.
#[derive(Clone, Debug)]
pub enum Change {
    Source(String),
    Field(String),
    Person(String),
    Date(String),
    Days(Option<Date>, Option<Date>),
    Kind(String),
    Location(String),
    Owner(String),
    Starred(bool),
    NamesOnly(bool),
}

impl Filters {
    /// The filters after a change, with what it does to the others.
    pub fn with(mut self, change: Change) -> Self {
        match change {
            Change::Source(source) => {
                // Whoever leaves Drive leaves what only Drive can answer.
                if source != FILE {
                    self = Self {
                        field: self.field,
                        person: self.person,
                        date: self.date,
                        from: self.from,
                        through: self.through,
                        ..Self::default()
                    };
                }
                self.source = source;
            }
            Change::Field(field) => self.field = field,
            Change::Person(person) => self.person = person,
            Change::Date(date) => {
                if date != "custom" {
                    (self.from, self.through) = (None, None);
                }
                self.date = date;
            }
            Change::Days(from, through) => (self.from, self.through) = (from, through),
            Change::Kind(kind) => self.kind = kind,
            Change::Location(location) => self.location = location,
            Change::Owner(owner) => self.owner = owner,
            Change::Starred(starred) => self.starred = starred,
            Change::NamesOnly(names_only) => self.names_only = names_only,
        }
        if self.asks_names_only() {
            // A name says nothing of who wrote what is in the file, nor where in it.
            (self.person, self.field) = (String::new(), String::new());
        }
        if self.narrows_files() || self.names_only {
            self.source = FILE.to_owned();
        }
        self
    }

    /// Whether a filter is set that only the list of the files answers.
    pub fn narrows_files(&self) -> bool {
        self.starred
            || [&self.kind, &self.location, &self.owner]
                .iter()
                .any(|filter| !filter.is_empty())
    }
    /// Whether files are found by their names alone. A folder has nothing else.
    pub fn asks_names_only(&self) -> bool {
        self.names_only || self.kind == "folder"
    }
    /// Whether Drive can be looked through without a word that is searched for.
    pub fn can_browse(&self) -> bool {
        self.source == FILE && self.field.is_empty() && self.person.is_empty()
    }
    /// Whether files are found by their names beside what is found in them.
    pub fn finds_names(&self) -> bool {
        self.field.is_empty()
            && self.person.is_empty()
            && (self.source.is_empty() || self.source == FILE)
    }
    pub fn are_days_in_order(&self) -> bool {
        self.date != "custom"
            || match (self.from, self.through) {
                (Some(from), Some(through)) => from <= through,
                _ => true,
            }
    }
    /// Whether there is anything the button that clears them would take away.
    pub fn are_set(&self) -> bool {
        self.date != DATES[0]
            || [&self.source, &self.person, &self.field]
                .iter()
                .any(|filter| !filter.is_empty())
    }

    /// The first moment that counts, and the first one after them.
    fn moments(&self, today: Date, zone: &TimeZone) -> (Option<i64>, Option<i64>) {
        let back = |days: i64| (today.checked_sub(days.days()).ok(), Some(today));
        let (first, last) = match self.date.as_str() {
            "today" => back(0),
            "week" => back(6),
            "month" => back(29),
            "custom" => (self.from, self.through),
            _ => (None, None),
        };
        let start = |day: Date| {
            let start = zone.to_timestamp(day.at(0, 0, 0, 0)).ok()?;
            Some(start.as_millisecond())
        };
        let after = last.and_then(|day| day.tomorrow().ok());
        (first.and_then(start), after.and_then(start))
    }

    /// What the workspace is asked for.
    pub fn request(&self, words: &str, today: Date, zone: &TimeZone) -> Value {
        let (from, to) = self.moments(today, zone);
        let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        let words: String = words.trim().chars().take(LONGEST).collect();
        let mut request = json!({
            "query": words, "ranking": "keyword", "limit": PAGE,
            "type": some(&self.source), "field": some(&self.field), "person": some(&self.person),
            "from": from, "to": to,
        });
        // The workspace takes a filter that is not there, and none that is null.
        if let Some(request) = request.as_object_mut() {
            request.retain(|_, value| !value.is_null());
        }
        request
    }
}

/// What is shown of what was found: with a filter of files only what is in those it leaves, and the name of a file not
/// for itself where something in it was found as well.
pub fn passages(found: &[Passage], filters: &Filters, files: &Files) -> Vec<Passage> {
    let left: HashSet<_> = files.left(filters).map(|file| file.id.as_str()).collect();
    let counts = |one: &&Passage| {
        !filters.narrows_files() || (one.is_file() && left.contains(one.resource.id.as_str()))
    };
    let is_name = |one: &Passage| {
        let file = files.get(&one.resource.id);
        one.kind() == "file" && file.is_some_and(|file| file.name == one.text)
    };
    let inside: HashSet<_> = found
        .iter()
        .filter(counts)
        .filter(|one| one.is_file() && !is_name(one))
        .map(|one| one.resource.id.as_str())
        .collect();
    let shown = found.iter().filter(counts).filter(|one| {
        !one.is_file() || !is_name(one) || !inside.contains(one.resource.id.as_str())
    });
    shown.cloned().collect()
}

/// The files that are found by their names, the last changed first, but for those among the `passages`. `named` are the
/// ones the words fit, or nothing where there are no words.
pub fn names(
    named: Option<&HashSet<String>>,
    request: &Value,
    filters: &Filters,
    passages: &[Passage],
    files: &Files,
) -> Vec<File> {
    if !filters.finds_names() {
        return vec![];
    }
    let known = passages.iter().filter(|one| one.is_file());
    let known: HashSet<_> = known.map(|one| &one.resource.id).collect();
    let (from, to) = (request["from"].as_i64(), request["to"].as_i64());
    let shown = files.left(filters).filter(|file| {
        !known.contains(&file.id)
            && from.is_none_or(|from| file.changed() >= from)
            && to.is_none_or(|to| file.changed() < to)
            && named.is_none_or(|named| named.contains(&file.id))
    });
    let mut shown: Vec<_> = shown.cloned().collect();
    shown.sort_by_key(|file| std::cmp::Reverse(file.changed()));
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(time: &str) -> Option<i64> {
        let time: jiff::Timestamp = time.parse().unwrap();
        Some(time.as_millisecond())
    }
    fn with(changes: impl IntoIterator<Item = Change>) -> Filters {
        let begun = Filters::default();
        changes.into_iter().fold(begun, Filters::with)
    }
    fn files() -> Files {
        let file = |id: &str, name: &str, more: Value| {
            let mut file = json!({
                "id": id, "name": name, "kind": "upload", "parentId": null, "modifiedAt": 1.0,
                "starred": true, "owner": { "id": "other", "name": "Grace", "me": false },
            });
            let more = more.as_object().unwrap().clone();
            file.as_object_mut().unwrap().extend(more);
            serde_json::from_value(file).unwrap()
        };
        Files::new(vec![
            file(
                "folder",
                "Reports",
                json!({ "kind": "folder", "trashedAt": 2.0 }),
            ),
            file("sheet", "Forecast.xlsx", json!({})),
            file("hidden", "Forecast.xlsx", json!({ "parentId": "folder" })),
            file("plain", "Forecast.xlsx", json!({ "starred": false })),
            file("doc", "Proposal.docx", json!({ "modifiedAt": 5.0 })),
        ])
    }
    fn passage(id: &str, file: &str, text: &str, anchor: &str) -> Passage {
        let kind = if file.is_empty() {
            "chat.message"
        } else {
            FILE
        };
        let passage = json!({
            "id": id, "text": text, "anchor": { "kind": anchor },
            "resource": { "type": kind, "id": file, "workspace": "w" },
        });
        serde_json::from_value(passage).unwrap()
    }
    fn ids(passages: &[Passage]) -> Vec<&str> {
        passages.iter().map(|one| one.id.as_str()).collect()
    }

    /// The page's first test: the clocks went forward that night.
    #[test]
    fn days_include_today_and_end_before_tomorrow() {
        let zone = TimeZone::get("America/Los_Angeles").unwrap();
        let today = Date::constant(2026, 3, 8);
        for (date, start) in [
            ("today", "2026-03-08T08:00:00Z"),
            ("week", "2026-03-02T08:00:00Z"),
            ("month", "2026-02-07T08:00:00Z"),
        ] {
            let filters = with([Change::Date(date.into())]);
            let request = filters.request("  notes  ", today, &zone);
            assert_eq!(request["query"], "notes");
            assert_eq!(request["from"].as_i64(), at(start), "{date}");
            assert_eq!(request["to"].as_i64(), at("2026-03-09T07:00:00Z"), "{date}");
        }
        let through = with([
            Change::Date("custom".into()),
            Change::Days(None, Some(today)),
        ]);
        let request = through.request("notes", today, &zone);
        assert!(request.get("from").is_none());
        assert_eq!(request["to"].as_i64(), at("2026-03-09T07:00:00Z"));
        assert!(
            Filters::default()
                .request("notes", today, &zone)
                .get("to")
                .is_none()
        );
    }

    /// The page's second test.
    #[test]
    fn filters_of_files_ask_the_list_and_go_with_drive() {
        let files = files();
        let filters = with([
            Change::Kind("sheet".into()),
            Change::Location("shared-with-me".into()),
            Change::Owner("-me".into()),
            Change::Starred(true),
            Change::Date("today".into()),
        ]);
        assert_eq!(filters.source, FILE);
        let left: Vec<_> = files.left(&filters).map(|file| &*file.id).collect();
        assert_eq!(left, ["sheet"]);
        let mine = filters.clone().with(Change::Owner("me".into()));
        assert_eq!(files.left(&mine).count(), 0);
        let left = filters.with(Change::Source("calendar.event".into()));
        assert_eq!(
            left,
            Filters {
                source: "calendar.event".into(),
                date: "today".into(),
                ..Filters::default()
            }
        );
    }

    #[test]
    fn names_alone_leave_nothing_that_asks_for_the_content() {
        let asked = [Change::Person("p1".into()), Change::Field("comment".into())];
        for change in [Change::NamesOnly(true), Change::Kind("folder".into())] {
            let filters = with(asked.clone()).with(change);
            assert!(filters.asks_names_only() && filters.can_browse());
            assert_eq!(filters.source, FILE);
        }
        assert!(!with(asked).finds_names());
    }

    #[test]
    fn days_of_ones_own_go_with_another_span() {
        let (one, two) = (Date::constant(2026, 3, 8), Date::constant(2026, 3, 9));
        let own = |from, through| {
            with([
                Change::Date("custom".into()),
                Change::Days(Some(from), Some(through)),
            ])
        };
        assert!(own(one, two).are_days_in_order() && own(one, one).are_days_in_order());
        assert!(!own(two, one).are_days_in_order());
        let week = own(two, one).with(Change::Date("week".into()));
        assert_eq!((week.from, week.through), (None, None));
        assert!(week.are_days_in_order() && week.are_set());
    }

    #[test]
    fn a_name_is_left_out_where_something_in_the_file_was_found() {
        let files = files();
        let found = [
            passage("title", "sheet", "Forecast.xlsx", "file"),
            passage("cell", "sheet", "Forecast 2027", "cell"),
            passage("alone", "doc", "Proposal.docx", "file"),
            passage("said", "", "Forecast.xlsx", "message"),
        ];
        let all = passages(&found, &Filters::default(), &files);
        assert_eq!(ids(&all), ["cell", "alone", "said"]);
        let docs = with([Change::Kind("doc".into())]);
        assert_eq!(ids(&passages(&found, &docs, &files)), ["alone"]);
    }

    #[test]
    fn names_are_those_not_found_inside_the_last_changed_first() {
        let files = files();
        let filters = with([Change::Source(FILE.into())]);
        let request = filters.request("", Date::constant(1970, 1, 1), &TimeZone::UTC);
        let shown = |named: Option<&HashSet<String>>, request: &Value, passages: &[Passage]| {
            let shown = names(named, request, &filters, passages, &files);
            shown.into_iter().map(|file| file.id).collect::<Vec<_>>()
        };
        assert_eq!(shown(None, &request, &[]), ["doc", "sheet", "plain"]);
        let inside = [passage("cell", "sheet", "Forecast 2027", "cell")];
        assert_eq!(shown(None, &request, &inside), ["doc", "plain"]);
        let named = HashSet::from(["plain".to_owned(), "hidden".to_owned()]);
        assert_eq!(shown(Some(&named), &request, &[]), ["plain"]);
        assert_eq!(
            shown(None, &json!({ "from": 2, "to": 9 }), &[]),
            ["doc"],
            "the days count for names as well"
        );
        let message = with([Change::Source("chat.message".into())]);
        assert!(names(None, &request, &message, &[], &files).is_empty());
    }
}
