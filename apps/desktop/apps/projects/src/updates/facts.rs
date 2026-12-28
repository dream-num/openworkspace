//! The numbers of a project's tasks that an update begins with (`projectProgressFacts` of `platform/core`). Only what the
//! person can see of the project is counted.

use std::collections::HashSet;

use ows_api::projects::project_get::Project;

use crate::sources::ms;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub open: i64,
    pub completed: i64,
    /// Of those that are done, the ones since the last update.
    pub finished: i64,
    pub overdue: i64,
    pub submitted: i64,
    /// Open tasks that wait for an open one.
    pub waiting: i64,
    pub high_priority_open: i64,
    pub parents_with_open_children: i64,
}
impl Facts {
    pub fn of(goal: &Project) -> Self {
        let mut facts = Self::default();
        let progress = goal.progress.as_ref();
        let since = progress.and_then(|known| known.updates.last());
        let since = since.map(|last| ms(&last.at).unwrap_or_default());
        let (mut seen, mut open) = (HashSet::new(), HashSet::new());
        for one in &goal.bindings {
            let Some(task) = &one.task_schedule else {
                continue;
            };
            let id = one.resource.id.as_str();
            if task.state == "dismissed" || !seen.insert(id) {
                continue;
            }
            if task.state == "done" {
                facts.completed += 1;
                let done = task.completed_at.as_deref().and_then(ms);
                if since.is_none_or(|since| done.is_some_and(|done| done > since)) {
                    facts.finished += 1;
                }
            } else {
                facts.open += 1;
                open.insert(id);
                facts.overdue += i64::from(task.overdue);
            }
        }
        let submitted = progress.iter().flat_map(|known| &known.pending);
        let submitted = submitted.map(|one| one.task_id.as_str());
        facts.submitted = submitted.collect::<HashSet<_>>().len() as i64;
        let Some(plan) = &goal.plan else {
            return facts;
        };
        let is_open = |id: &str| open.contains(id);
        let waiting = plan.dependencies.iter();
        let waiting = waiting.filter(|link| is_open(&link.before) && is_open(&link.after));
        let waiting = waiting.map(|link| link.after.as_str());
        facts.waiting = waiting.collect::<HashSet<_>>().len() as i64;
        let rows = plan.work.iter().flat_map(|table| &table.rows);
        let rows = rows.filter(|row| is_open(&row.task_id));
        let mut parents = HashSet::new();
        for row in rows {
            facts.high_priority_open += i64::from(row.priority.as_deref() == Some("high"));
            let parent = row.parent_task.as_deref().filter(|id| is_open(id));
            parents.extend(parent);
        }
        facts.parents_with_open_children = parents.len() as i64;
        facts
    }
    /// Whether nothing was shared of the project so far.
    pub fn is_first(&self, goal: &Project) -> bool {
        let progress = goal.progress.as_ref();
        progress.is_none_or(|known| known.updates.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn goal(plan: Value, progress: Value) -> Project {
        let task = |id: &str, more: Value| {
            let mut task = json!({ "state": "open", "overdue": false });
            for (name, value) in more.as_object().into_iter().flatten() {
                task[name] = value.clone();
            }
            json!({
                "id": id, "taskSchedule": task,
                "resource": { "workspace": "w", "type": "todos.item", "id": id },
            })
        };
        let bindings = json!([
            task("a", json!({ "overdue": true })),
            task("b", json!({})),
            // The same task twice counts once.
            task("b", json!({})),
            task(
                "c",
                json!({ "state": "done", "completedAt": "2027-01-02T08:00:00Z" })
            ),
            task(
                "d",
                json!({ "state": "done", "completedAt": "2027-01-04T08:00:00Z" })
            ),
            task("e", json!({ "state": "dismissed" })),
        ]);
        let all = json!({ "id": "p", "bindings": bindings, "plan": plan, "progress": progress });
        serde_json::from_value(all).unwrap()
    }

    #[test]
    fn tasks_are_counted_once_and_by_what_became_of_them() {
        let facts = Facts::of(&goal(Value::Null, Value::Null));
        let counts = (facts.open, facts.completed, facts.overdue, facts.finished);
        assert_eq!(counts, (2, 2, 1, 2));
        let last = json!({ "id": "u", "at": "2027-01-03T08:00:00Z", "author": "p", "text": "", "health": "onTrack" });
        let said = json!({ "version": 1, "updates": [last], "pending": [
            { "taskId": "a", "author": "p", "at": "" }, { "taskId": "a", "author": "p", "at": "" },
        ] });
        let goal = goal(Value::Null, said);
        let facts = Facts::of(&goal);
        assert_eq!((facts.finished, facts.submitted), (1, 1));
        assert!(!facts.is_first(&goal));
    }

    #[test]
    fn what_waits_and_what_is_above_others_counts_while_both_are_open() {
        let row = |id: &str, more: Value| {
            let mut row = json!({ "taskId": id, "values": [], "stage": "planned" });
            for (name, value) in more.as_object().into_iter().flatten() {
                row[name] = value.clone();
            }
            row
        };
        let plan = json!({
            "milestones": [], "taskOrder": [],
            "dependencies": [
                { "before": "a", "after": "b" }, { "before": "c", "after": "b" },
                { "before": "c", "after": "a" },
            ],
            "work": { "stages": [], "fields": [], "rows": [
                row("a", json!({ "priority": "high" })),
                row("b", json!({ "parentTask": "a" })),
                row("c", json!({ "priority": "high", "parentTask": "a" })),
            ] },
        });
        let facts = Facts::of(&goal(plan, Value::Null));
        assert_eq!(facts.waiting, 1);
        assert_eq!(facts.high_priority_open, 1);
        assert_eq!(facts.parents_with_open_children, 1);
    }
}
