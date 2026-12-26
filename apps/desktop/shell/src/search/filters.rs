//! What narrows a scope. Each has only what the workspace really does for it.

use super::scope::Scope;
use jiff::{ToSpan, civil::Date, tz::TimeZone};

/// The days something is of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Span {
    #[default]
    Any,
    Today,
    /// So many days up to today, which is one of them.
    Past(i32),
    /// So many days from today on.
    Coming(i32),
    /// Two days that both count, of which either may be open.
    Between(Option<Date>, Option<Date>),
}
impl Span {
    /// The first of the days, and the one after the last.
    pub fn days(self, today: Date) -> (Option<Date>, Option<Date>) {
        let on = |date: Date, by: i32| date.checked_add(by.days()).ok();
        match self {
            Self::Any => (None, None),
            Self::Today => (Some(today), on(today, 1)),
            Self::Past(days) => (on(today, 1 - days), on(today, 1)),
            Self::Coming(days) => (Some(today), on(today, days)),
            Self::Between(first, last) => (first, last.and_then(|last| on(last, 1))),
        }
    }
    /// The same as moments, for what the workspace knows by the moment.
    pub fn moments(self, today: Date, zone: &TimeZone) -> (Option<i64>, Option<i64>) {
        let begins = |day: Date| {
            let start = day.to_zoned_datetime(zone.clone()).ok()?;
            Some(start.timestamp().as_millisecond())
        };
        let (first, after) = self.days(today);
        (first.and_then(begins), after.and_then(begins))
    }
    /// The text id of its name. Days of the person's own are named by themselves.
    pub fn name(self) -> &'static str {
        match self {
            Self::Any => "shell.find.date.any",
            Self::Today => "shell.find.date.today",
            Self::Past(..=7) => "shell.find.date.week",
            Self::Past(_) => "shell.find.date.month",
            Self::Coming(..=7) => "shell.find.date.nextWeek",
            Self::Coming(_) => "shell.find.date.nextMonth",
            Self::Between(..) => "shell.find.date.custom",
        }
    }
}

/// Someone or a conversation that was chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Picked {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Filters {
    /// Who wrote it, or whose it is.
    pub person: Option<Picked>,
    pub room: Option<Picked>,
    pub span: Span,
    /// The type of a file or of what a message brings, the source of a content, the state of a task.
    pub kind: String,
    /// Files by their names alone, mails with something attached.
    pub only: bool,
}
impl Filters {
    pub fn are_set(&self) -> bool {
        *self != Self::default()
    }
}

/// One of the things a scope is narrowed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    Person,
    Room,
    Kind,
    Span,
    Only,
}
impl Scope {
    pub fn chips(self) -> &'static [Chip] {
        match self {
            Self::Messages => &[Chip::Person, Chip::Room, Chip::Span, Chip::Kind],
            Self::Files => &[Chip::Kind, Chip::Person, Chip::Span, Chip::Only],
            Self::Mail => &[Chip::Person, Chip::Span, Chip::Only],
            Self::Events => &[Chip::Span],
            Self::Tasks => &[Chip::Kind],
            Self::Contents => &[Chip::Kind, Chip::Person, Chip::Span],
            _ => &[],
        }
    }
    /// The days that are offered. An event is looked for ahead as well.
    pub fn spans(self) -> &'static [Span] {
        if self == Self::Events {
            &[
                Span::Any,
                Span::Today,
                Span::Coming(7),
                Span::Coming(30),
                Span::Past(30),
            ]
        } else {
            &[Span::Any, Span::Today, Span::Past(7), Span::Past(30)]
        }
    }
    /// The kinds that are offered, with the text ids of their names. The sources of contents the workspace names.
    pub fn kinds(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Messages => &[
                ("file", "shell.find.has.file"),
                ("link", "shell.find.has.link"),
                ("image", "shell.find.has.image"),
                ("video", "shell.find.has.video"),
            ],
            Self::Files => &[
                ("doc", "shell.find.type.doc"),
                ("smartdoc", "shell.find.type.smartdoc"),
                ("sheet", "shell.find.type.sheet"),
                ("base", "shell.find.type.base"),
                ("slide", "shell.find.type.slide"),
                ("board", "shell.find.type.board"),
                ("pdf", "shell.find.type.pdf"),
                ("image", "shell.find.type.image"),
                ("video", "shell.find.type.video"),
                ("audio", "shell.find.type.audio"),
                ("archive", "shell.find.type.archive"),
                ("folder", "shell.find.type.folder"),
            ],
            Self::Tasks => &[
                ("open", "shell.find.tasks.open"),
                ("done", "shell.find.tasks.done"),
            ],
            _ => &[],
        }
    }
    /// Whether the workspace has an answer without a word of the person's. A message needs one, or what it brings.
    pub fn answers(self, filters: &Filters) -> bool {
        match self {
            Self::Messages => !filters.kind.is_empty(),
            Self::Mail => filters.are_set(),
            Self::All | Self::Contents => false,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn the_days_are_those_of_the_page() {
        let today = date(2026, 3, 2);
        assert_eq!(Span::Any.days(today), (None, None));
        let one = (Some(today), Some(date(2026, 3, 3)));
        assert_eq!(Span::Today.days(today), one);
        // Seven days with today: six before it.
        let week = (Some(date(2026, 2, 24)), Some(date(2026, 3, 3)));
        assert_eq!(Span::Past(7).days(today), week);
        let ahead = (Some(today), Some(date(2026, 3, 9)));
        assert_eq!(Span::Coming(7).days(today), ahead);
        // Both of the person's own days count.
        let own = Span::Between(Some(date(2026, 1, 1)), Some(date(2026, 1, 31)));
        let month = (Some(date(2026, 1, 1)), Some(date(2026, 2, 1)));
        assert_eq!(own.days(today), month);
        assert_eq!(Span::Between(None, None).days(today), (None, None));
    }

    #[test]
    fn a_day_begins_where_the_person_is() {
        let zone = TimeZone::get("Asia/Shanghai").unwrap();
        let (first, after) = Span::Today.moments(date(2026, 1, 1), &zone);
        assert_eq!(first, Some(1_767_196_800_000));
        assert_eq!(after.unwrap() - first.unwrap(), 86_400_000);
    }

    #[test]
    fn a_message_is_not_looked_for_with_nothing() {
        let none = Filters::default();
        assert!(!Scope::Messages.answers(&none));
        let files = Filters {
            kind: "file".into(),
            ..none.clone()
        };
        assert!(Scope::Messages.answers(&files) && files.are_set());
        assert!(Scope::Files.answers(&none) && !none.are_set());
    }

    #[test]
    fn what_narrows_a_scope_is_offered_with_its_choices() {
        for scope in [Scope::Messages, Scope::Files, Scope::Tasks] {
            assert!(scope.chips().contains(&Chip::Kind));
            assert!(!scope.kinds().is_empty());
        }
        assert!(Scope::Rooms.chips().is_empty() && Scope::All.chips().is_empty());
        assert!(Scope::Events.spans().contains(&Span::Coming(7)));
    }
}
