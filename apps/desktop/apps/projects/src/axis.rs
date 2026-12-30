//! The days a timeline shows, and what moving a task by days does to its times.

use jiff::{
    Timestamp, ToSpan,
    civil::{Date, DateTime},
    tz::TimeZone,
};
use ows_api::projects::project_get::{Dependency, Project};

use crate::{
    goal::Record,
    sources::{Item, Kind},
};

/// How wide a day may be drawn.
pub const WIDTHS: [f32; 4] = [26., 36., 55., 86.];

pub fn day_of(ms: i64, zone: &TimeZone) -> Date {
    local(ms, zone).date()
}
fn local(ms: i64, zone: &TimeZone) -> DateTime {
    let at = Timestamp::from_millisecond(ms).unwrap_or_default();
    at.to_zoned_datetime(zone.clone()).datetime()
}
/// The first and the last day of something. What ends at midnight ends on the day before.
pub fn days_of(item: &Item, zone: &TimeZone) -> Option<(Date, Date)> {
    let start = item.start?;
    let end = item
        .end
        .filter(|end| *end > start)
        .map_or(start, |end| end - 1);
    Some((day_of(start, zone), day_of(end, zone)))
}

/// How many days there are before what is planned first, and after what is last.
const BESIDE: i32 = 90;

#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub origin: Date,
    pub length: i32,
    /// Where today is, which may be before the axis begins or after its end.
    pub today: i32,
    /// The part something is in.
    pub first: i32,
    pub last: i32,
}
/// The days something has on the axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Span {
    pub first: i32,
    pub last: i32,
    /// It goes on before the axis begins, or after its end.
    pub before: bool,
    pub after: bool,
}
impl Axis {
    /// From the first to the last date of the project, whatever day it is now.
    pub fn of(goal: &Project, items: &[Item], today: Date, zone: &TimeZone) -> Self {
        let plan = goal.plan();
        let marks = plan.milestones.iter().map(|mark| mark.date.as_str());
        let plans = plan.baselines.iter().flatten();
        let plans = plans.flat_map(|one| [one.start.as_str(), one.end.as_str()]);
        let days = marks.chain(plans).filter_map(|day| day.parse().ok());
        let mut days = days.collect::<Vec<Date>>();
        days.extend(goal.deadline().map(|at| day_of(at, zone)));
        let items = items.iter().filter(|item| item.status != "dismissed");
        let items = items.filter_map(|item| days_of(item, zone));
        days.extend(items.flat_map(|(first, last)| [first, last]));
        let first = days.iter().min().copied().unwrap_or(today);
        let last = days.iter().max().copied().unwrap_or(today);
        let origin = first.saturating_sub(i64::from(BESIDE).days());
        Self {
            origin,
            length: between(origin, last) + BESIDE + 1,
            today: between(origin, today),
            first: between(origin, first),
            last: between(origin, last),
        }
    }
    pub fn index(&self, day: Date) -> i32 {
        between(self.origin, day)
    }
    pub fn at(&self, index: i32) -> Date {
        self.origin.saturating_add(i64::from(index).days())
    }
    pub fn holds(&self, index: i32) -> bool {
        (0..self.length).contains(&index)
    }
    /// The days from one date to another, as far as the axis has them.
    pub fn span(&self, first: Date, last: Date) -> Option<Span> {
        let (first, last) = (self.index(first), self.index(last));
        (last >= 0 && first < self.length).then(|| Span {
            first: first.max(0),
            last: last.min(self.length - 1),
            before: first < 0,
            after: last >= self.length,
        })
    }
}
/// On which side of what is in sight something lies: before it, or after it. `from` and `wide` are what is in sight, in
/// days.
pub fn aside(span: &Span, point: bool, (from, wide): (f32, f32), day: f32) -> Option<bool> {
    // The day a task is due by is a diamond in the middle of it, a little wider than twelve pixels.
    let half = 6. * std::f32::consts::SQRT_2 / day;
    let middle = span.first as f32 + 0.5;
    let (first, last) = if point {
        (middle - half, middle + half)
    } else {
        (span.first as f32, span.last as f32 + 1.)
    };
    if last <= from {
        Some(true)
    } else {
        (first >= from + wide).then_some(false)
    }
}
pub fn between(first: Date, last: Date) -> i32 {
    first.until(last).map_or(0, |span| span.get_days())
}

/// Which part of a bar is taken hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    All,
    Start,
    End,
}
/// The new times of a task.
#[derive(Clone, Debug, PartialEq)]
pub enum Moved {
    Block {
        start: DateTime,
        end: DateTime,
        zone: String,
    },
    /// A day alone, or a day and a time of it.
    Due { due: String, zone: Option<String> },
}
/// Moves a task by whole days in its own zone, so that its hour stays the same when the clocks change.
pub fn shift(item: &Item, days: i32, part: Part, zone: &TimeZone) -> Option<Moved> {
    let own = item.zone.as_ref().and_then(|zone| TimeZone::get(zone).ok());
    let zone = own.unwrap_or_else(|| zone.clone());
    let name = zone.iana_name().unwrap_or("UTC").to_owned();
    let start = item.start?;
    let by = i64::from(days).days();
    let moved = |at: i64, moves: bool| {
        let at = local(at, &zone);
        if moves {
            at.checked_add(by).ok()
        } else {
            Some(at)
        }
    };
    if let Some(end) = item.end {
        let start = moved(start, part != Part::End)?;
        let end = moved(end, part != Part::Start)?;
        return (end > start).then_some(Moved::Block {
            start,
            end,
            zone: name,
        });
    }
    let day = item.due_date.as_ref()?.parse::<Date>().ok()?;
    if item.due_at.is_some() {
        let due = moved(start, true)?.strftime("%Y-%m-%dT%H:%M").to_string();
        return Some(Moved::Due {
            due,
            zone: Some(name),
        });
    }
    let due = day.checked_add(by).ok()?.to_string();
    Some(Moved::Due { due, zone: None })
}

/// Why a task may not go as it is planned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Warning {
    /// It is planned before what it waits for ends.
    Overlap,
    /// What it waits for is still open.
    Blocked,
}
/// The warning of a task with the name of what it waits for.
pub fn warning(task: &Item, tasks: &[Item], links: &[Dependency]) -> Option<(Warning, String)> {
    if task.kind != Kind::Task || task.done() {
        return None;
    }
    let before = links.iter().filter(|link| link.after == task.id);
    let before = before.filter_map(|link| tasks.iter().find(|one| one.id == link.before));
    let open = before.filter(|one| !one.done()).collect::<Vec<_>>();
    let clash = open.iter().find(|one| clashes(one, task));
    let clash = clash.map(|one| (Warning::Overlap, one.title.clone()));
    clash.or_else(|| Some((Warning::Blocked, open.first()?.title.clone())))
}
/// Whether one task is planned before the open one it waits for ends.
pub fn clashes(before: &Item, after: &Item) -> bool {
    let end = before.end.or(before.start).unwrap_or_default();
    !before.done() && after.start.is_some_and(|start| end > start)
}

/// How something in the schedule stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Planned,
    Done,
    Late,
    Event,
}
pub fn state(item: &Item) -> State {
    if item.kind != Kind::Task {
        return State::Event;
    }
    // What is due at the end of a day has its last moment there, and a time that ends with the day the one after it.
    let after_due = item.end.zip(item.due);
    let after_due = after_due.is_some_and(|(end, due)| end > due + 1);
    if item.done() {
        State::Done
    } else if item.overdue || after_due {
        State::Late
    } else {
        State::Planned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::ms;
    use jiff::civil::date;

    fn block(start: &str, end: &str, zone: &str) -> Item {
        Item {
            kind: Kind::Task,
            start: ms(start),
            end: ms(end),
            zone: Some(zone.into()),
            ..Item::default()
        }
    }

    #[test]
    fn a_task_keeps_its_hour_when_the_clocks_change() {
        // New York goes to summer time on 8 March 2026.
        let task = block(
            "2026-03-06T14:00:00Z",
            "2026-03-06T15:00:00Z",
            "America/New_York",
        );
        let Some(Moved::Block { start, end, zone }) = shift(&task, 3, Part::All, &TimeZone::UTC)
        else {
            panic!("a block");
        };
        assert_eq!(start, date(2026, 3, 9).at(9, 0, 0, 0));
        assert_eq!(end, date(2026, 3, 9).at(10, 0, 0, 0));
        assert_eq!(zone, "America/New_York");
        // An end cannot be dragged before the beginning.
        assert_eq!(shift(&task, -1, Part::End, &TimeZone::UTC), None);
    }

    #[test]
    fn a_task_with_only_a_day_moves_that() {
        let task = Item {
            kind: Kind::Task,
            start: ms("2026-03-02T00:00:00Z"),
            due_date: Some("2026-03-02".into()),
            ..Item::default()
        };
        let moved = shift(&task, 5, Part::All, &TimeZone::UTC);
        assert_eq!(
            moved,
            Some(Moved::Due {
                due: "2026-03-07".into(),
                zone: None
            })
        );
    }

    #[test]
    fn a_day_that_ends_at_midnight_is_one_day() {
        let day = block("2026-03-02T00:00:00Z", "2026-03-03T00:00:00Z", "UTC");
        assert_eq!(
            days_of(&day, &TimeZone::UTC),
            Some((date(2026, 3, 2), date(2026, 3, 2)))
        );
    }

    #[test]
    fn what_waits_for_an_open_task_is_warned_of() {
        let mut first = block("2026-03-02T09:00:00Z", "2026-03-04T09:00:00Z", "UTC");
        first.id = "a".into();
        first.title = "Draft".into();
        let mut then = block("2026-03-03T09:00:00Z", "2026-03-05T09:00:00Z", "UTC");
        then.id = "b".into();
        let links = [Dependency {
            before: "a".into(),
            after: "b".into(),
        }];
        let warned = |all: &[Item; 2]| warning(&all[1], all, &links).map(|one| one.0);
        assert_eq!(
            warned(&[first.clone(), then.clone()]),
            Some(Warning::Overlap)
        );
        then.start = ms("2026-03-04T09:00:00Z");
        assert_eq!(
            warned(&[first.clone(), then.clone()]),
            Some(Warning::Blocked)
        );
        first.status = "done".into();
        assert_eq!(warned(&[first, then]), None);
    }

    #[test]
    fn the_axis_goes_from_the_first_to_the_last_date() {
        let mut goal = Project {
            deadline_at: Some("2026-04-10T00:00:00Z".into()),
            ..Project::default()
        };
        let mut task = block("2026-03-02T09:00:00Z", "2026-03-04T09:00:00Z", "UTC");
        let of = |goal: &Project, items: &[Item], today: Date| {
            Axis::of(goal, items, today, &TimeZone::UTC)
        };
        let axis = of(&goal, &[task.clone()], date(2027, 3, 2));
        assert_eq!(axis.at(axis.first), date(2026, 3, 2));
        assert_eq!(axis.at(axis.last), date(2026, 4, 10));
        assert_eq!((axis.first, axis.length), (90, axis.last + 91));
        // Today is far behind all that, and what was dismissed counts for nothing.
        assert!(!axis.holds(axis.today));
        task.status = "dismissed".into();
        let axis = of(&goal, &[task], date(2027, 3, 2));
        assert_eq!(axis.at(axis.first), date(2026, 4, 10));
        // With no date at all it is about today.
        goal.deadline_at = None;
        let axis = of(&goal, &[], date(2026, 3, 2));
        assert_eq!((axis.first, axis.last, axis.today), (90, 90, 90));
    }

    #[test]
    fn what_leaves_the_axis_is_cut_at_its_end() {
        let axis = Axis {
            origin: date(2026, 3, 1),
            length: 31,
            today: 0,
            first: 0,
            last: 30,
        };
        let span = axis.span(date(2026, 2, 20), date(2026, 3, 3)).unwrap();
        assert_eq!((span.first, span.last), (0, 2));
        assert!(span.before && !span.after);
        assert_eq!(axis.span(date(2026, 4, 1), date(2026, 4, 2)), None);
    }

    #[test]
    fn a_bar_out_of_sight_is_on_one_side() {
        let span = |first, last| Span {
            first,
            last,
            ..Span::default()
        };
        // Ten days are in sight, from the tenth on.
        let side = |span: Span, point| aside(&span, point, (10., 10.), 26.);
        assert_eq!(side(span(5, 9), false), Some(true));
        assert_eq!(side(span(5, 10), false), None);
        assert_eq!(side(span(20, 21), false), Some(false));
        assert_eq!(side(span(19, 21), false), None);
        assert_eq!(side(span(9, 9), true), Some(true));
        assert_eq!(side(span(20, 20), true), Some(false));
    }

    #[test]
    fn a_time_that_ends_with_the_day_it_is_due_is_not_late() {
        let mut task = block("2026-03-02T09:00:00Z", "2026-03-03T00:00:00Z", "UTC");
        task.due = task.end.map(|end| end - 1);
        assert_eq!(state(&task), State::Planned);
        task.end = task.end.map(|end| end + 1);
        assert_eq!(state(&task), State::Late);
    }
}
