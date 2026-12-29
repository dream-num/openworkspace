//! Every change of the project's work: cells, places, whole tables and tasks. One runs at a time, and what it left is
//! read again afterwards, whether it worked or not.

use std::{collections::HashSet, sync::Arc};

use gpui::{Context, SharedString, Window};
use ows_api::Value;
use ows_client::{Api, CallError};
use ows_ui::{Calls, Words};
use serde_json::json;

use super::{
    Told, Work,
    grid::{self, Area, MOST},
    label,
    model::{self, Project, Put, Table, change_rows, empty_view, stored},
};
use crate::{
    goal::{Get, Update, WorkChange, zone_name},
    sources::{self, Item, Kind},
};

/// One cell and what goes into it.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub task: String,
    pub field: String,
    pub values: Vec<String>,
}
/// Where a task that is made in place goes.
#[derive(Clone, Debug, Default)]
pub struct Place {
    /// The group it stands in.
    pub group: String,
    pub path: Vec<(String, String)>,
    pub lane: Option<String>,
    pub parent: Option<String>,
    pub before: Option<String>,
}
/// What to change of a task itself.
#[derive(Clone, Debug, Default)]
pub struct Edit {
    pub owner: Option<String>,
    pub title: Option<String>,
    /// The day it is due, or none.
    pub due: Option<Option<String>>,
}

/// Saves the whole table from the revision it was made of.
fn save(api: &Api, project: &str, version: i64, table: &Table) -> Result<Arc<Project>, CallError> {
    let input = json!({ "projectId": project, "expectedVersion": version, "work": table });
    api.call::<Update>(&input).map(Arc::new)
}

impl Work {
    fn run<T: Send + 'static>(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(Api) -> Result<T, CallError> + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.told = None;
        self.error = None;
        cx.notify();
        cx.work_in(window, work, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(answer) => then(this, answer, window, cx),
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            this.goal.update(cx, |goal, cx| goal.saved(cx));
            this.settle(cx);
        });
    }
    /// Puts a change among what can be taken back.
    fn remember(&mut self, before: Arc<Table>, version: i64) {
        let is_known = self.edits.version == self.current.version;
        let mut past = if is_known {
            std::mem::take(&mut self.edits.past)
        } else {
            vec![]
        };
        if past.len() > 9 {
            past.remove(0);
        }
        past.push(before);
        self.edits = super::Edits {
            version,
            past,
            future: vec![],
        };
    }
    /// Takes a project that was saved here.
    fn saved(&mut self, project: Arc<Project>, before: Option<Arc<Table>>) {
        match before {
            Some(before) => self.remember(before, project.version),
            None => self.edits = super::Edits::default(),
        }
        self.newest = Some(project);
    }
    fn persist(
        &mut self,
        table: Table,
        is_undoable: bool,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (id, version) = (self.current.id.clone(), self.current.version);
        let before = is_undoable.then(|| self.table.clone());
        self.run(
            window,
            cx,
            move |api| save(&api, &id, version, &table),
            |this, project, window, cx| {
                this.saved(project, before);
                then(this, window, cx);
            },
        );
    }
    /// Saves stages, fields and rules. This can be taken back.
    pub fn write(
        &mut self,
        table: Table,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.persist(table, true, window, cx, then);
    }
    /// Saves the views of the team.
    pub fn save_team(
        &mut self,
        table: Table,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.persist(table, false, window, cx, then);
    }

    fn steps(&self, is_back: bool) -> &[Arc<Table>] {
        if self.edits.version != self.current.version {
            return &[];
        }
        if is_back {
            &self.edits.past
        } else {
            &self.edits.future
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.steps(true).is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.steps(false).is_empty()
    }
    pub fn restore(&mut self, is_back: bool, window: &Window, cx: &mut Context<Self>) {
        let Some(target) = self.steps(is_back).last().cloned() else {
            return;
        };
        let (id, version) = (self.current.id.clone(), self.current.version);
        let now = self.table.clone();
        self.run(
            window,
            cx,
            move |api| save(&api, &id, version, &target),
            move |this, project, _, _| {
                let edits = &mut this.edits;
                let (from, to) = if is_back {
                    (&mut edits.past, &mut edits.future)
                } else {
                    (&mut edits.future, &mut edits.past)
                };
                from.pop();
                to.push(now);
                edits.version = project.version;
                this.newest = Some(project);
            },
        );
    }

    /// The tasks in the order they stand in without a view.
    fn ordered(&self) -> Vec<String> {
        let sorted = self.model.sorted(&self.tasks, &empty_view("list"));
        sorted.into_iter().map(|item| item.id).collect()
    }
    fn say_changed(&mut self, cells: usize, tasks: usize, cx: &Context<Self>) {
        if cells > 1 {
            let counts = [
                ("cells", (cells as i64).into()),
                ("tasks", (tasks as i64).into()),
            ];
            self.told = Some(Told {
                text: cx.text_with("projects.work.changedCells", &counts),
                task: None,
            });
        }
    }
    /// Changes some cells at once. Others may change other cells of the project meanwhile.
    pub fn change_cells(
        &mut self,
        changes: Vec<Change>,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if changes.is_empty() {
            return;
        }
        let mut next = (*self.table).clone();
        let mut checked = vec![];
        for change in &changes {
            let id = std::slice::from_ref(&change.task);
            let line = next
                .rows
                .iter()
                .position(|line| line.task_id == change.task);
            let previous = stored(line.map(|at| &next.rows[at]), &change.field);
            let one = Table {
                rows: line.map(|at| next.rows[at].clone()).into_iter().collect(),
                ..Table::default()
            };
            let mut one = change_rows(&one, id, id, &change.field, &change.values, &Put::Stay);
            let changed = one.rows.remove(0);
            match line {
                Some(at) => next.rows[at] = changed,
                None => next.rows.push(changed),
            }
            checked.push(json!({
                "taskId": change.task, "field": change.field, "values": change.values,
                "previous": previous,
            }));
        }
        let cells = changes.len();
        let tasks: HashSet<String> = changes.into_iter().map(|change| change.task).collect();
        let count = tasks.len();
        if self
            .current
            .plan
            .as_ref()
            .is_none_or(|plan| plan.work.is_none())
        {
            return self.persist(next, true, window, cx, move |this, window, cx| {
                this.say_changed(cells, count, cx);
                then(this, window, cx);
            });
        }
        let version = self.current.version;
        let input = json!({
            "projectId": self.current.id, "expectedVersion": version, "changes": checked,
        });
        self.run(
            window,
            cx,
            move |api| api.call::<WorkChange>(&input),
            move |this, answer, window, cx| {
                // What was merged with somebody else's change cannot be taken back without theirs.
                if answer["version"].as_i64() == Some(version + 1)
                    && this.current.version == version
                {
                    let mut project = (*this.current).clone();
                    project.version = version + 1;
                    if let Some(plan) = &mut project.plan {
                        plan.work = Some(next);
                    }
                    this.saved(Arc::new(project), Some(this.table.clone()));
                } else {
                    this.edits = super::Edits::default();
                }
                this.say_changed(cells, count, cx);
                then(this, window, cx);
            },
        );
    }
    /// Writes one value into some tasks, and moves them where that is said.
    #[expect(clippy::too_many_arguments, reason = "what is changed, and by whom")]
    pub fn change(
        &mut self,
        ids: Vec<String>,
        field: &str,
        values: Vec<String>,
        put: Put,
        lane: Option<String>,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.busy {
            return;
        }
        if let Some((lane, by)) = lane.zip(self.view.swimlane.clone()) {
            let moved = change_rows(&self.table, &self.ordered(), &ids, field, &values, &put);
            let order = order_of(&moved);
            let lane = Some(lane).filter(|lane| !lane.is_empty());
            let lane = lane.into_iter().collect::<Vec<_>>();
            let next = change_rows(&moved, &order, &ids, &by, &lane, &Put::Stay);
            return self.persist(next, true, window, cx, then);
        }
        if field == "owner" {
            let item = ids.first().and_then(|id| self.task(id)).cloned();
            let item = item.filter(|item| ids.len() == 1 && self.is_own(item));
            let (Some(item), Some(owner)) = (item, values.first()) else {
                return self.fail(Some(label("sharedOnly", cx)), cx);
            };
            if item.assignee.as_ref().map(|who| &who.id) != Some(owner) {
                let edit = Edit {
                    owner: Some(owner.clone()),
                    ..Edit::default()
                };
                return self.edit(&item, edit, window, cx, |this, window, cx| {
                    this.edits = super::Edits::default();
                    then(this, window, cx);
                });
            }
            if put == Put::Stay {
                return then_now(self, window, cx, then);
            }
        }
        if put == Put::Stay && ids.len() <= MOST {
            let changes = ids.into_iter().map(|task| Change {
                task,
                field: field.into(),
                values: values.clone(),
            });
            return self.change_cells(changes.collect(), window, cx, then);
        }
        let next = change_rows(&self.table, &self.ordered(), &ids, field, &values, &put);
        let count = ids.len();
        self.persist(next, true, window, cx, move |this, window, cx| {
            this.say_changed(count, count, cx);
            then(this, window, cx);
        });
    }
    /// A move across levels is one project revision. A Tasks reassignment has its own version.
    pub fn move_to_group(
        &mut self,
        ids: Vec<String>,
        path: &[(String, String)],
        put: Put,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy
            || ids.is_empty()
            || path.iter().any(|(field, value)| {
                field == "state"
                    || (field == "parentTask"
                        && !value.is_empty()
                        && ids.iter().any(|id| !self.model.can_parent(id, value)))
            })
        {
            return;
        }
        let changed: Vec<_> = path
            .iter()
            .filter(|(field, value)| {
                ids.iter().any(|id| {
                    self.task(id).is_some_and(|item| {
                        self.model
                            .values(item, field)
                            .first()
                            .map_or("", String::as_str)
                            != value
                    })
                })
            })
            .collect();
        if changed.len() > 1 && changed.iter().any(|(field, _)| field == "owner") {
            return self.fail(Some(label("reassignFirst", cx)), cx);
        }
        if changed.len() <= 1 {
            if changed.is_empty() && put == Put::Stay {
                return;
            }
            let (field, values) = changed.first().map_or(("", vec![]), |(field, value)| {
                (
                    field.as_str(),
                    Some(value.clone())
                        .filter(|v| !v.is_empty())
                        .into_iter()
                        .collect(),
                )
            });
            return self.change(ids, field, values, put, None, window, cx, |_, _, _| {});
        }
        let mut next = change_rows(&self.table, &self.ordered(), &ids, "", &[], &put);
        let order = order_of(&next);
        for (field, value) in changed {
            let values = Some(value.clone())
                .filter(|v| !v.is_empty())
                .into_iter()
                .collect::<Vec<_>>();
            next = change_rows(&next, &order, &ids, field, &values, &Put::Stay);
        }
        self.persist(next, true, window, cx, |_, _, _| {});
    }

    /// Whether a task was made in the project's own list, where the project says who has it.
    pub fn is_own(&self, item: &Item) -> bool {
        item.list.is_some() && item.list.as_deref() == self.list()
    }
    /// Changes the task itself, in Tasks.
    pub fn edit(
        &mut self,
        item: &Item,
        edit: Edit,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let mut input = json!({ "item": item.id, "expectedVersion": item.version });
        if let Some(owner) = edit.owner {
            input["projectAssignee"] = owner.into();
        }
        if let Some(title) = edit.title {
            input["title"] = title.into();
        }
        if let Some(due) = edit.due {
            // Another day keeps the time of day it is due at, also over a change of the clock.
            let zone = item.due_zone.clone();
            let at = item.due_at.as_deref().and_then(sources::ms).zip(zone);
            input["due"] = match (due, at) {
                (Some(day), Some((at, zone))) => match sources::local(at, &zone) {
                    Some(local) => {
                        input["dueTimeZone"] = zone.into();
                        format!("{day}T{}", local.strftime("%H:%M")).into()
                    }
                    None => day.into(),
                },
                (Some(day), None) => day.into(),
                (None, _) => Value::Null,
            };
        }
        self.run(
            window,
            cx,
            move |api| api.call_value("todos.item.update", &input),
            |this, task, window, cx| {
                this.heard(&task, cx);
                then(this, window, cx);
            },
        );
    }
    pub fn schedule(
        &mut self,
        task: &Item,
        zone: &jiff::tz::TimeZone,
        value: Option<(jiff::civil::DateTime, jiff::civil::DateTime)>,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (act, input) = crate::details::timing::schedule_input(task, zone, value);
        self.run(
            window,
            cx,
            move |api| api.call_value(act, &input),
            move |this, task, window, cx| {
                this.heard(&task, cx);
                then(this, window, cx);
            },
        );
    }
    /// Shows a task as Tasks has just answered it, until the project was read again.
    fn heard(&mut self, task: &Value, cx: &mut Context<Self>) {
        self.goal.update(cx, |goal, cx| goal.heard_task(task, cx));
    }
    /// Finishes a task, or takes it up again. Its steps stay as they are.
    pub fn complete(&mut self, item: &Item, window: &Window, cx: &mut Context<Self>) {
        let (is_done, id) = (item.done(), item.id.clone());
        self.run(
            window,
            cx,
            move |api| {
                if is_done {
                    return api.call_value("todos.item.reopen", &json!({ "item": id }));
                }
                let input = json!({ "item": id, "steps": "leave" });
                let answer = api.call_value("todos.item.complete", &input)?;
                Ok(answer["item"].clone())
            },
            |this, task, _, cx| this.heard(&task, cx),
        );
    }
    /// Takes a task that somebody else proposed, or does not.
    pub fn respond(&mut self, item: &Item, takes: bool, window: &Window, cx: &mut Context<Self>) {
        let (id, version) = (item.id.clone(), item.version);
        self.run(
            window,
            cx,
            move |api| {
                if takes {
                    let input = json!({ "item": id, "expectedVersion": version });
                    api.call_value("todos.item.confirm", &input)
                } else {
                    api.call_value("todos.item.dismiss", &json!({ "item": id }))
                }
            },
            |this, task, _, cx| this.heard(&task, cx),
        );
    }

    /// Puts what was copied into some boxes of cells, each as often as it fits.
    pub fn paste(
        &mut self,
        targets: &[Item],
        fields: &[String],
        text: &str,
        areas: &[Area],
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        match pasted(&self.model, targets, fields, text, areas) {
            Ok(changes) => self.change_cells(changes, window, cx, |_, _, _| {}),
            Err(why) => {
                let words = match why {
                    Refusal::TooMany => label("rangeLimit", cx),
                    Refusal::Shape => label("pasteError", cx),
                    Refusal::Cell(row, column) => {
                        let at = [
                            ("row", (row as i64).into()),
                            ("column", (column as i64).into()),
                        ];
                        cx.text_with("projects.work.pasteInvalid", &at)
                    }
                };
                self.fail(Some(words), cx);
            }
        }
    }

    /// What a task that is made in this view has from the start: only what its filters leave no choice about. A filter
    /// never says who has a task, when it is due or that it is done.
    pub fn defaults(&self) -> Vec<(String, String)> {
        let (view, model) = (&self.view, &self.model);
        let mut found: Vec<(String, String)> = vec![];
        let mut set = |field: &str, value: &str| {
            found.retain(|(one, _)| one != field);
            found.push((field.into(), value.into()));
        };
        if !view.any || view.filters.len() == 1 {
            for (at, one) in view.filters.iter().enumerate() {
                let mut others = view.filters.iter().enumerate();
                let field = model.field(&one.field);
                if one.op != "is"
                    || one.value.is_empty()
                    || others.any(|(other, two)| other != at && two.field == one.field)
                    || !grid::is_writable(&one.field, field)
                    || one.field == "parentTask"
                    || field.is_some_and(|field| field.kind == "relation")
                {
                    continue;
                }
                let value = model.resolved(&one.field, &one.value);
                let is_offered = model.options(&one.field).is_none()
                    || model.option(&one.field, value).is_some();
                let is_valid = field.is_none_or(|field| grid::is_valid(field, &[value.into()]));
                if is_offered && is_valid {
                    set(&one.field, value);
                }
            }
        }
        if let Some((by, slice)) = view.slice_by.as_ref().zip(self.slice.as_ref())
            && grid::is_writable(by, model.field(by))
        {
            set(by, slice);
        }
        found
    }
    /// Makes a task by its title alone, where it stands.
    pub fn create(
        &mut self,
        title: String,
        place: Place,
        window: &Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Some(list) = self.list().map(str::to_owned) else {
            return self.fail(Some(label("sharedOnly", cx)), cx);
        };
        let mut defaults = self.defaults();
        let mut set = |field: &str, value: String| {
            defaults.retain(|(one, _)| one != field);
            defaults.push((field.into(), value));
        };
        let group = self.group();
        if place.path.is_empty() && !group.is_empty() && group != "state" {
            set(group, place.group);
        }
        for (field, value) in place.path {
            set(&field, value);
        }
        if let Some(parent) = place.parent {
            set("parentTask", parent);
        }
        if let Some((lane, by)) = place.lane.zip(self.view.swimlane.as_deref()) {
            set(by, lane);
        }
        let owner = defaults.iter().position(|(field, _)| field == "owner");
        let owner = owner.map(|at| defaults.remove(at).1);
        let mut input = json!({ "title": title, "list": list, "busy": false });
        if let Some(owner) = owner.filter(|owner| !owner.is_empty()) {
            input["projectAssignee"] = owner.into();
        }
        let put = self.put(defaults, place.before, cx);
        self.run(
            window,
            cx,
            move |api| {
                let made = api.call_value("todos.item.create", &input)?;
                let id = made["id"].as_str().unwrap_or_default().to_owned();
                let placed = put.run(&api, &id);
                Ok((id, placed))
            },
            move |this, (id, placed), window, cx| {
                this.placed(&id, &title, placed, cx);
                then(this, window, cx);
            },
        );
    }
    /// Says where a task that was made with everything it has goes in this view.
    pub fn created(&mut self, id: String, title: String, window: &Window, cx: &mut Context<Self>) {
        let put = self.put(self.defaults(), None, cx);
        let task = id.clone();
        self.run(
            window,
            cx,
            move |api| Ok(put.run(&api, &task)),
            move |this, placed, _, cx| this.placed(&id, &title, placed, cx),
        );
    }
    fn put(
        &self,
        defaults: Vec<(String, String)>,
        before: Option<String>,
        cx: &Context<Self>,
    ) -> Placing {
        Placing {
            project: self.current.id.clone(),
            zone: zone_name(cx),
            table: self.table.clone(),
            ordered: self.ordered(),
            defaults,
            before,
        }
    }
    fn placed(
        &mut self,
        id: &str,
        title: &str,
        placed: Result<Option<Arc<Project>>, CallError>,
        cx: &mut Context<Self>,
    ) {
        let task = Some(id.to_owned());
        match placed {
            Ok(project) => {
                if let Some(project) = project {
                    self.saved(project, None);
                }
                let view = &self.view;
                let is_narrow = !view.query.is_empty()
                    || !view.scope.is_empty()
                    || !view.filters.is_empty()
                    || self.slice.is_some()
                    || !view.hidden.is_empty()
                    || !super::is_grid(view);
                if is_narrow {
                    let title = [("title", title.to_owned().into())];
                    let text = cx.text_with("projects.work.addedTask", &title);
                    self.told = Some(Told { text, task });
                }
            }
            Err(error) => {
                let why = format!("{} {}", label("created", cx), cx.problem(&error));
                self.error = Some(why.into());
                self.told = Some(Told {
                    text: SharedString::from(title.to_owned()),
                    task,
                });
            }
        }
    }
}

fn then_now(
    work: &mut Work,
    window: &Window,
    cx: &mut Context<Work>,
    then: impl FnOnce(&mut Work, &mut Window, &mut Context<Work>) + 'static,
) {
    let _ = work;
    cx.defer_in(window, then);
}
fn order_of(table: &Table) -> Vec<String> {
    let lines = table.rows.iter();
    lines.map(|line| line.task_id.clone()).collect()
}

/// The cells of a task that was just made, once the project knows it.
struct Placing {
    project: String,
    zone: Option<String>,
    table: Arc<Table>,
    ordered: Vec<String>,
    defaults: Vec<(String, String)>,
    before: Option<String>,
}
impl Placing {
    fn run(self, api: &Api, id: &str) -> Result<Option<Arc<Project>>, CallError> {
        if self.before.is_none() && self.defaults.is_empty() {
            return Ok(None);
        }
        let input = json!({ "projectId": self.project, "scheduleZone": self.zone });
        let fresh = api.call::<Get>(&input)?;
        let kept = fresh.plan.as_ref().and_then(|plan| plan.work.clone());
        let table = kept.unwrap_or_else(|| (*self.table).clone());
        let mut order = self.ordered;
        order.extend(order_of(&table));
        order.push(id.into());
        let mut known = HashSet::new();
        order.retain(|id| known.insert(id.clone()));
        let ids = [id.to_owned()];
        let put = self.before.map_or(Put::Stay, Put::Before);
        let mut next = change_rows(&table, &order, &ids, "", &[], &put);
        for (field, value) in self.defaults {
            let value = Some(value).filter(|value| !value.is_empty());
            let value = value.into_iter().collect::<Vec<_>>();
            next = change_rows(&next, &order_of(&next), &ids, &field, &value, &Put::Stay);
        }
        save(api, &self.project, fresh.version, &next).map(Some)
    }
}

/// Why something cannot be pasted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    TooMany,
    /// It does not fit into what is chosen.
    Shape,
    /// One of its cells cannot go where it would, by its row and column.
    Cell(usize, usize),
}
pub fn pasted(
    model: &model::Model,
    targets: &[Item],
    fields: &[String],
    text: &str,
    areas: &[Area],
) -> Result<Vec<Change>, Refusal> {
    let cells = grid::parse(text).ok_or(Refusal::TooMany)?;
    let size = cells[0].len();
    if let Some(uneven) = cells.iter().position(|row| row.len() != size) {
        return Err(Refusal::Cell(uneven + 1, size.min(cells[uneven].len()) + 1));
    }
    let mut changes = vec![];
    let mut seen = HashSet::new();
    for area in areas {
        let height = cells.len().max(area.high());
        let width = size.max(area.wide());
        if changes.len() + height * width > MOST {
            return Err(Refusal::TooMany);
        }
        if !height.is_multiple_of(cells.len()) || !width.is_multiple_of(size) {
            return Err(Refusal::Shape);
        }
        for row in 0..height {
            for column in 0..width {
                let refused = Refusal::Cell(row + 1, column + 1);
                let at = (area.top + row, area.left + column);
                let target = targets.get(at.0).filter(|item| item.kind == Kind::Task);
                let (Some(target), Some(key)) = (target, fields.get(at.1)) else {
                    return Err(refused);
                };
                let field = model.field(key);
                let raw = &cells[row % cells.len()][column % size];
                let values = grid::read(raw, field, model.options(key)).ok_or(refused)?;
                let is_loop = key == "parentTask"
                    && values
                        .first()
                        .is_some_and(|parent| !model.can_parent(&target.id, parent));
                let is_itself = field.is_some_and(|field| field.kind == "relation")
                    && values.contains(&target.id);
                if !grid::is_writable(key, field) || is_loop || is_itself || !seen.insert(at) {
                    return Err(refused);
                }
                changes.push(Change {
                    task: target.id.clone(),
                    field: key.clone(),
                    values,
                });
            }
        }
    }
    Ok(changes)
}

#[cfg(test)]
mod tests;
