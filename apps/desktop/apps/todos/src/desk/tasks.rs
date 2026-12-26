//! What the widget needs of the to-dos: whose they are, their order, the spans of time they stand in, and the words for
//! their dates. The page's is `modules/calendar/client/TasksWidget.tsx`.

use gpui::{App, SharedString};
use jiff::{ToSpan, civil::Date};
use ows_api::todos::item_list::Item;
use ows_ui::{Language, When, Words};
use std::cmp::Ordering;

/// How far "the next days" reach.
pub const DAYS: i64 = 7;

#[derive(Clone, Debug, PartialEq)]
pub struct Due {
    pub date: Date,
    /// `17:00`, in the zone it was chosen in.
    pub time: Option<String>,
    pub zone: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: String,
    pub title: SharedString,
    pub done: bool,
    pub due: Option<Due>,
    pub starred: bool,
    pub position: f64,
    pub read_only: bool,
    /// It has steps that are not done yet.
    pub steps: bool,
}
impl Task {
    /// One that was just made.
    pub fn new(
        id: String,
        title: impl Into<SharedString>,
        due: Option<Due>,
        position: f64,
    ) -> Self {
        Self {
            id,
            title: title.into(),
            done: false,
            due,
            starred: false,
            position,
            read_only: false,
            steps: false,
        }
    }
    pub fn of(item: Item) -> Self {
        let due = item.due.and_then(|due| {
            Some(Due {
                date: due.date.parse().ok()?,
                time: due.time,
                zone: due.time_zone,
            })
        });
        Self {
            id: item.id,
            title: item.title.into(),
            done: item.state == "done",
            due,
            starred: item.starred,
            position: item.position,
            read_only: item.access == "read",
            steps: item.steps.done < item.steps.total,
        }
    }
    pub fn date(&self) -> Option<Date> {
        self.due.as_ref().map(|due| due.date)
    }
    pub fn is_late(&self, today: Date) -> bool {
        !self.done && self.date().is_some_and(|date| date < today)
    }
}

/// What is this person's to do. What waits for an approval is decided elsewhere, and a step is shown with the to-do it
/// belongs to.
pub fn is_mine(item: &Item, me: &str) -> bool {
    let whose = item.assigned_to.as_ref().unwrap_or(&item.owner);
    let approval = (item.source.as_ref()).is_some_and(|from| from.r#type == "approvals.request");
    whose.id == me && item.parent.is_none() && !approval
}

/// By the day and the time it is due, what has none last; then what has a star, then as the person put them.
pub fn by_date(one: &Task, two: &Task) -> Ordering {
    let due = match (&one.due, &two.due) {
        (Some(one), Some(two)) => {
            // A day without a time comes after its last hour.
            let time = |due: &Due| due.time.clone().unwrap_or_else(|| "24".into());
            one.date.cmp(&two.date).then(time(one).cmp(&time(two)))
        }
        (one, two) => two.is_some().cmp(&one.is_some()),
    };
    due.then(two.starred.cmp(&one.starred))
        .then(one.position.total_cmp(&two.position))
}

pub fn after(date: Date, days: i64) -> Date {
    date.saturating_add(days.days())
}
/// The first Monday after a day.
pub fn next_monday(today: Date) -> Date {
    after(
        today,
        7 - i64::from(today.weekday().to_monday_zero_offset()),
    )
}
/// The days a menu offers, each once: on a Sunday tomorrow is the next Monday.
pub fn offered(today: Date) -> Vec<Date> {
    let mut days = vec![today, after(today, 1), next_monday(today)];
    days.dedup();
    days
}
fn away(today: Date, date: Date) -> i32 {
    (date - today).get_days()
}

/// A span of time with what is due in it.
pub struct Lane<'a> {
    pub name: &'static str,
    /// The day something new in it is due on.
    pub date: Option<Date>,
    pub tasks: Vec<&'a Task>,
}
pub fn lanes(open: &[Task], today: Date) -> [Lane<'_>; 3] {
    let week = after(today, DAYS);
    let within = |is: &dyn Fn(Option<Date>) -> bool| {
        let tasks = open.iter().filter(|task| is(task.date()));
        tasks.collect::<Vec<_>>()
    };
    [
        Lane {
            name: "todos.desk.lane.today",
            date: Some(today),
            tasks: within(&|date| date.is_some_and(|date| date <= today)),
        },
        Lane {
            name: "todos.desk.lane.week",
            date: Some(next_monday(today)),
            tasks: within(&|date| date.is_some_and(|date| date > today && date <= week)),
        },
        Lane {
            name: "todos.desk.lane.later",
            date: None,
            tasks: within(&|date| date.is_none_or(|date| date > week)),
        },
    ]
}

/// `today`, `Tue`, `Jan 5`; `long` for `Tuesday`.
pub fn day(date: Date, today: Date, long: bool, cx: &App) -> SharedString {
    let days = away(today, date);
    match days {
        -1 => return cx.text("todos.desk.yesterday"),
        0 => return cx.text("todos.desk.today"),
        1 => return cx.text("todos.desk.tomorrow"),
        _ => {}
    }
    let near = (2..DAYS as i32).contains(&days);
    match (cx.language(), near) {
        (Language::English, true) if long => date.strftime("%A").to_string(),
        (Language::Chinese, true) if long => {
            let letter = cx.clock().weekday(date.weekday(), true);
            format!("\u{661f}\u{671f}{letter}")
        }
        (_, true) => cx.clock().weekday(date.weekday(), false),
        (Language::English, false) => date.strftime("%b %-d").to_string(),
        (Language::Chinese, false) => {
            format!("{}\u{6708}{}\u{65e5}", date.month(), date.day())
        }
    }
    .into()
}
/// A day as the menu offers it.
pub fn offer(date: Date, today: Date, cx: &App) -> SharedString {
    if date == next_monday(today) && away(today, date) > 1 {
        cx.text("todos.desk.nextMonday")
    } else {
        day(date, today, false, cx)
    }
}

/// What the dialogs show: made up, and the same as on the page.
pub fn made_up(cx: &App) -> (Vec<Task>, Vec<Task>) {
    let today = cx.clock().now().date();
    let task = |id: &str, due: Option<i64>, done: bool| {
        let title = cx.text(&format!("todos.desk.sample.{id}"));
        let due = due.map(|days| Due {
            date: after(today, days),
            time: None,
            zone: None,
        });
        Task {
            done,
            ..Task::new(id.into(), title, due, 0.)
        }
    };
    let open = [
        ("scope", Some(0)),
        ("reply", Some(0)),
        ("review", Some(3)),
        ("interviews", Some(4)),
        ("roster", None),
    ];
    let done = ["room", "notes"].map(|id| task(id, Some(0), true));
    (
        open.map(|(id, due)| task(id, due, false)).into(),
        done.into(),
    )
}

/// The day in the person's zone, as the workspace is asked for what was done on it.
pub fn edges(day: Date, cx: &App) -> (Option<String>, Option<String>) {
    let zone = &cx.clock().zone;
    let at = |date: Date| {
        let start = date.to_zoned_datetime(zone.clone()).ok()?;
        Some(start.timestamp().to_string())
    };
    (at(day), at(after(day, 1)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn task(id: &str, due: Option<(Date, Option<&str>)>) -> Task {
        let due = due.map(|(date, time)| Due {
            date,
            time: time.map(str::to_owned),
            zone: None,
        });
        Task::new(id.into(), id.to_owned(), due, 0.)
    }
    fn names(tasks: &[&Task]) -> Vec<String> {
        tasks.iter().map(|task| task.id.clone()).collect()
    }
    /// A Saturday.
    const TODAY: Date = date(2026, 12, 26);

    #[test]
    fn what_is_due_first_comes_first() {
        let day = |day: i8, time| Some((date(2026, 12, day), time));
        let mut tasks = [
            task("none", None),
            Task {
                starred: true,
                ..task("star", None)
            },
            task("later", day(28, None)),
            task("whole", day(26, None)),
            task("evening", day(26, Some("18:00"))),
            task("morning", day(26, Some("09:30"))),
            Task {
                position: -1.,
                ..task("above", None)
            },
        ];
        tasks.sort_by(by_date);
        let order: Vec<_> = tasks.iter().map(|task| task.id.as_str()).collect();
        let expected = [
            "morning", "evening", "whole", "later", "star", "above", "none",
        ];
        assert_eq!(order, expected);
    }
    #[test]
    fn the_next_monday_is_never_today() {
        assert_eq!(next_monday(TODAY), date(2026, 12, 28));
        assert_eq!(next_monday(date(2026, 12, 28)), date(2027, 1, 4));
        assert_eq!(offered(TODAY).len(), 3);
        // On a Sunday it is tomorrow, and is offered once.
        assert_eq!(offered(date(2026, 12, 27)).len(), 2);
    }
    #[test]
    fn a_span_holds_what_is_due_in_it() {
        let on = |month: i8, day: i8, year: i16| Some((date(year, month, day), None));
        let tasks = [
            task("late", on(12, 20, 2026)),
            task("today", on(12, 26, 2026)),
            task("soon", on(12, 27, 2026)),
            task("last", on(1, 2, 2027)),
            task("later", on(1, 3, 2027)),
            task("none", None),
        ];
        let [now, week, later] = lanes(&tasks, TODAY);
        assert_eq!(names(&now.tasks), ["late", "today"]);
        assert_eq!(names(&week.tasks), ["soon", "last"]);
        assert_eq!(names(&later.tasks), ["later", "none"]);
        assert!(tasks[0].is_late(TODAY) && !tasks[1].is_late(TODAY));
    }
}
