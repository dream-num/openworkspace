//! Where a project stands, reckoned from its plan and its tasks: how far it is, what comes next, and where its days lie
//! in three months.

use crate::{
    axis::{between, day_of},
    goal::Record,
    sources::ms,
};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use ows_api::projects::project_get::{Binding, Milestone, Plan, Project};
use std::cmp::Reverse;

/// As many projects as the largest size has room for.
pub const SHOWN: usize = 4;

/// A milestone with a day that can be read.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub id: String,
    pub title: String,
    pub date: Date,
    pub done: bool,
}
/// The to-dos of a project, counted only where it has no milestones: its own page measures in the same order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tasks {
    pub done: usize,
    pub total: usize,
    pub next: Option<String>,
}
#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub id: String,
    pub title: String,
    pub owner_id: String,
    pub owner: Option<String>,
    pub can_edit: bool,
    pub created: Option<Date>,
    pub deadline: Option<Date>,
    /// Written whole when one of its milestones changes, against the version it was read at.
    pub plan: Option<Plan>,
    pub version: i64,
    pub tasks: Option<Tasks>,
}

impl Stand {
    pub fn of(goal: &Project, zone: &TimeZone) -> Self {
        Self {
            id: goal.id.clone(),
            title: goal.title.clone(),
            owner_id: goal.owner_id.clone(),
            owner: goal
                .person(&goal.owner_id)
                .and_then(|owner| owner.name.clone()),
            can_edit: goal.can_edit.unwrap_or(false),
            created: ms(&goal.created_at).map(|at| day_of(at, zone)),
            deadline: goal.deadline().map(|at| day_of(at, zone)),
            plan: goal.plan.clone(),
            version: goal.version,
            tasks: None,
        }
    }
    fn milestones(&self) -> &[Milestone] {
        self.plan.as_ref().map_or(&[], |plan| &plan.milestones)
    }
    /// Its milestones by their days.
    pub fn marks(&self) -> Vec<Mark> {
        let mut marks: Vec<_> = (self.milestones().iter())
            .filter_map(|mark| {
                Some(Mark {
                    id: mark.id.clone(),
                    title: mark.title.clone(),
                    date: mark.date.parse().ok()?,
                    done: mark.done,
                })
            })
            .collect();
        marks.sort_by_key(|mark| mark.date);
        marks
    }
    pub fn next(&self) -> Option<Mark> {
        self.marks().into_iter().find(|mark| !mark.done)
    }
    /// How far it is, only where that can be counted.
    pub fn share(&self) -> Option<f32> {
        let marks = self.milestones();
        if !marks.is_empty() {
            let done = marks.iter().filter(|mark| mark.done).count();
            return Some(done as f32 / marks.len() as f32);
        }
        let tasks = self.tasks.as_ref().filter(|tasks| tasks.total > 0)?;
        Some(tasks.done as f32 / tasks.total as f32)
    }
    /// The plan with one of its milestones on another day, or reached.
    pub fn with(&self, id: &str, date: Date, done: bool) -> Option<Plan> {
        let mut plan = self.plan.clone()?;
        let mark = plan.milestones.iter_mut().find(|mark| mark.id == id)?;
        mark.date = date.to_string();
        mark.done = done;
        Some(plan)
    }
}

fn todos(goal: &Project) -> impl Iterator<Item = &Binding> {
    (goal.bindings.iter()).filter(|binding| binding.resource.r#type == "todos.item")
}
/// Whether its to-dos have to be asked for: they are measured only where there is nothing better.
pub fn wants_tasks(goal: &Project) -> bool {
    let planned = (goal.plan.as_ref()).is_some_and(|plan| !plan.milestones.is_empty());
    !planned && todos(goal).next().is_some()
}
pub fn tasks_of(goal: &Project) -> Tasks {
    let mut tasks = Tasks::default();
    for binding in todos(goal) {
        let title = binding.title.as_ref().filter(|title| !title.is_empty());
        let (Some(title), Some(schedule)) = (title, &binding.task_schedule) else {
            continue;
        };
        match schedule.state.as_str() {
            "dismissed" => continue,
            "done" => tasks.done += 1,
            _ if tasks.next.is_none() => tasks.next = Some(title.clone()),
            _ => {}
        }
        tasks.total += 1;
    }
    tasks
}

/// Those that are shown: the ones that were, in their order, so that none changes its place and its hue when a milestone
/// is ticked; then the person's own; then what is due first.
pub fn chosen(mut goals: Vec<Project>, first: &[String], me: &str) -> Vec<Project> {
    goals.sort_by_cached_key(|goal| {
        let place = first.iter().position(|id| *id == goal.id);
        let mine = goal.owner_id == me || goal.person(me).is_some();
        let next = (goal.plan.iter().flat_map(|plan| &plan.milestones))
            .filter(|mark| !mark.done)
            .map(|mark| mark.date.clone())
            .min();
        let due = next.or_else(|| goal.deadline_at.clone());
        (
            place.unwrap_or(SHOWN),
            !mine,
            due.unwrap_or_else(|| "9".to_owned()),
            Reverse(goal.updated_at.clone()),
        )
    });
    goals.truncate(SHOWN);
    goals
}

/// Three months from the one that was going on two weeks ago, so that what was just reached stays in sight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Months {
    pub from: Date,
    pub until: Date,
}
/// Where a project lies in them, in shares of their width. What began before them or ends after them has no round end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub from: f32,
    pub to: f32,
    pub early: bool,
    pub late: bool,
    /// As far as the last milestone that was reached.
    pub reached: Option<f32>,
}
impl Months {
    pub fn around(today: Date) -> Self {
        let from = today.saturating_sub(14.days()).first_of_month();
        Self {
            from,
            until: from.saturating_add(3.months()),
        }
    }
    fn long(&self) -> f32 {
        between(self.from, self.until) as f32
    }
    /// The middle of a day.
    pub fn at(&self, date: Date) -> f32 {
        (between(self.from, date) as f32 + 0.5) / self.long()
    }
    pub fn holds(&self, date: Date) -> bool {
        (self.from..self.until).contains(&date)
    }
    /// The first day of each, and where it begins.
    pub fn starts(&self) -> [(Date, f32); 3] {
        [0, 1, 2].map(|month: i64| {
            let start = self.from.saturating_add(month.months());
            (start, between(self.from, start) as f32 / self.long())
        })
    }
    pub fn bar(&self, stand: &Stand) -> Option<Bar> {
        let marks = stand.marks();
        let days = || marks.iter().map(|mark| mark.date).chain(stand.deadline);
        let end = days().max()?;
        let begin = days().chain(stand.created).min()?;
        if end < self.from || begin >= self.until {
            return None;
        }
        let reached = marks.iter().rev().find(|mark| mark.done);
        let reached = reached.map(|mark| self.at(mark.date)).filter(|at| *at > 0.);
        Some(Bar {
            from: self.at(begin).max(0.),
            to: self.at(end).min(1.),
            early: begin < self.from,
            late: end >= self.until,
            reached: reached.map(|at| at.min(1.)),
        })
    }
}

/// What the dialogs show: the page's three projects around the day it is.
pub fn sample(today: Date, words: impl Fn(&str) -> String) -> Vec<Stand> {
    let make = |id: &str, title: &str, owner: &str, marks: &[(&str, i64, bool)]| {
        let milestones = marks.iter().enumerate().map(|(at, (title, days, done))| {
            let date = today.saturating_add(days.days());
            Milestone {
                id: format!("{id}{at}"),
                title: words(title),
                date: date.to_string(),
                done: *done,
                ..Milestone::default()
            }
        });
        let owner = words(owner);
        Stand {
            id: id.to_owned(),
            title: words(title),
            owner_id: format!("sample-{owner}"),
            owner: Some(owner),
            can_edit: true,
            plan: Some(Plan {
                milestones: milestones.collect(),
                ..Plan::default()
            }),
            version: 1,
            ..Stand::default()
        }
    };
    vec![
        make(
            "sample-a",
            "projects.desk.sample.launch",
            "projects.desk.sample.mei",
            &[
                ("projects.desk.sample.scope", -20, true),
                ("projects.desk.sample.build", -9, true),
                ("projects.desk.sample.test", -3, true),
                ("projects.desk.sample.candidate", 4, false),
                ("projects.desk.sample.live", 18, false),
            ],
        ),
        make(
            "sample-b",
            "projects.desk.sample.portal",
            "projects.desk.sample.jon",
            &[
                ("projects.desk.sample.prototype", -14, true),
                ("projects.desk.sample.trial", 9, false),
                ("projects.desk.sample.open", 34, false),
            ],
        ),
        make(
            "sample-c",
            "projects.desk.sample.move",
            "projects.desk.sample.ada",
            &[
                ("projects.desk.sample.count", -10, true),
                ("projects.desk.sample.rehearsal", 0, false),
                ("projects.desk.sample.second", 16, false),
                ("projects.desk.sample.switch", 32, false),
                ("projects.desk.sample.wrap", 48, false),
            ],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    const TODAY: Date = date(2026, 12, 26);

    fn goal(id: &str, value: ows_api::Value) -> Project {
        let mut goal: Project = serde_json::from_value(value).unwrap_or_default();
        goal.id = id.to_owned();
        goal
    }

    #[test]
    fn a_project_is_as_far_as_its_milestones() {
        let stands = sample(TODAY, str::to_owned);
        let shares: Vec<_> = stands.iter().filter_map(Stand::share).collect();
        assert_eq!(shares, [0.6, 1. / 3., 0.2]);
        let next: Vec<_> = stands.iter().filter_map(Stand::next).collect();
        let days: Vec<_> = next.iter().map(|mark| between(TODAY, mark.date)).collect();
        assert_eq!(days, [4, 9, 0]);
        assert_eq!(Stand::default().share(), None);
    }

    #[test]
    fn to_dos_count_where_there_are_no_milestones() {
        let mut stand = Stand {
            tasks: Some(Tasks {
                done: 1,
                total: 4,
                next: None,
            }),
            ..Stand::default()
        };
        assert_eq!(stand.share(), Some(0.25));
        stand.plan = sample(TODAY, str::to_owned)[0].plan.clone();
        assert_eq!(stand.share(), Some(0.6));
        stand.plan = None;
        stand.tasks = Some(Tasks::default());
        assert_eq!(stand.share(), None);
    }

    #[test]
    fn the_first_order_stays() {
        let mark = |date: &str| {
            serde_json::json!({ "plan": { "dependencies": [], "milestones":
                [{ "id": "m", "title": "M", "date": date, "done": false, "taskIds": [] }] } })
        };
        let goals = || {
            ["a", "b", "c", "d", "e"]
                .into_iter()
                .zip([
                    "2027-01-05",
                    "2027-01-02",
                    "2027-01-04",
                    "2027-01-03",
                    "2027-01-01",
                ])
                .map(|(id, date)| {
                    let mut goal = goal(id, serde_json::json!({}));
                    goal.plan = serde_json::from_value(mark(date)["plan"].clone()).ok();
                    goal
                })
                .collect::<Vec<_>>()
        };
        let ids = |goals: Vec<Project>| goals.into_iter().map(|goal| goal.id).collect::<Vec<_>>();
        assert_eq!(ids(chosen(goals(), &[], "me")), ["e", "b", "d", "c"]);
        let first = ["d".to_owned(), "e".to_owned()];
        assert_eq!(ids(chosen(goals(), &first, "me")), ["d", "e", "b", "c"]);
        // The person's own come before what is due earlier.
        let mut own = goals();
        own[0].owner_id = "me".to_owned();
        assert_eq!(ids(chosen(own, &[], "me")), ["a", "e", "b", "d"]);
    }

    #[test]
    fn three_months_keep_what_was_just_reached() {
        let months = Months::around(TODAY);
        assert_eq!(months.from, date(2026, 12, 1));
        assert_eq!(months.until, date(2027, 3, 1));
        assert_eq!(Months::around(date(2027, 1, 9)).from, date(2026, 12, 1));
        assert!(months.holds(date(2027, 2, 28)) && !months.holds(date(2027, 3, 1)));
        assert_eq!(months.starts()[0].1, 0.);
        assert!((months.at(TODAY) - 25.5 / 90.).abs() < 0.0001);
    }

    #[test]
    fn a_bar_ends_where_the_months_do() {
        let months = Months::around(TODAY);
        let mut stand = sample(TODAY, str::to_owned).remove(0);
        let bar = months.bar(&stand).unwrap();
        assert!(!bar.early && !bar.late);
        assert_eq!(bar.from, months.at(date(2026, 12, 6)));
        assert_eq!(bar.reached, Some(months.at(date(2026, 12, 23))));
        stand.created = Some(date(2026, 3, 1));
        stand.deadline = Some(date(2027, 6, 1));
        let bar = months.bar(&stand).unwrap();
        assert_eq!(
            (bar.from, bar.to, bar.early, bar.late),
            (0., 1., true, true)
        );
        // One that was only made has no days to show, and one that is over is not here any more.
        stand.plan = None;
        stand.deadline = None;
        assert_eq!(months.bar(&stand), None);
        stand.deadline = Some(date(2026, 11, 30));
        assert_eq!(months.bar(&stand), None);
    }

    #[test]
    fn a_change_keeps_the_rest_of_the_plan() {
        let stand = sample(TODAY, str::to_owned).remove(1);
        let plan = stand.with("sample-b1", date(2027, 1, 8), true).unwrap();
        assert_eq!(plan.milestones.len(), 3);
        assert_eq!(plan.milestones[1].date, "2027-01-08");
        assert!(plan.milestones[1].done && !plan.milestones[2].done);
        assert_eq!(stand.with("other", TODAY, true), None);
    }
}
