//! What a project's tasks are looked at by: stages, fields and saved views, and what follows from them without asking
//! anybody. The rules are the page's (`platform/core/src/project-work.ts`, `modules/projects/client/work-model.ts`),
//! so that one view shows the same tasks in the same order in both.

use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

use gpui::SharedString;
use jiff::{ToSpan, civil::Date};
pub use ows_api::projects::project_get::{
    Column, Field, Filter, Project, Row as Line, Sort, Stage as Choice, Value2 as Cell, View,
    Work as Table,
};

use crate::sources::{Item, Kind};

mod grouping;
pub use grouping::{MAX_LEVELS, levels, set_levels};

/// The tones a stage or an option can have, in the order they are given out.
pub const COLORS: [&str; 9] = [
    "slate", "blue", "teal", "green", "yellow", "orange", "red", "pink", "purple",
];
/// What a task says without a field of the project's own.
pub const COLUMNS: [&str; 15] = [
    "title",
    "stage",
    "priority",
    "owner",
    "due",
    "state",
    "milestone",
    "blocked",
    "id",
    "author",
    "createdAt",
    "updated",
    "completedAt",
    "parentTask",
    "children",
];
pub const KINDS: [&str; 19] = [
    "single", "multiple", "text", "longText", "number", "percent", "currency", "person", "people",
    "date", "range", "checkbox", "url", "file", "cycle", "relation", "lookup", "rollup", "formula",
];
pub const AGGREGATES: [&str; 4] = ["sum", "average", "minimum", "maximum"];
pub const ARITHMETIC: [&str; 4] = ["add", "subtract", "multiply", "divide"];
/// The stage a task is in before anybody moved it.
pub const PLANNED: &str = "planned";

pub fn is_computed(kind: &str) -> bool {
    matches!(kind, "formula" | "lookup" | "rollup")
}
pub fn is_numeric(kind: &str) -> bool {
    matches!(kind, "number" | "currency" | "percent")
}
/// Whether several values stand in one cell of this kind.
pub fn is_many(kind: &str) -> bool {
    matches!(kind, "people" | "multiple" | "file" | "relation")
}
pub fn is_number(value: &str, kind: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    let mut parts = digits.splitn(2, '.');
    let (whole, rest) = (parts.next().unwrap_or_default(), parts.next());
    let only = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    let is_plain = only(whole)
        && rest.is_none_or(only)
        && !(whole.is_empty() && rest.unwrap_or_default().is_empty());
    let number = value.parse::<f64>().ok().filter(|_| is_plain);
    number.is_some_and(|number| {
        number.is_finite() && (kind != "percent" || (0. ..=100.).contains(&number))
    })
}
pub fn aggregate(how: &str, values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    Some(match how {
        "minimum" => values.iter().copied().fold(f64::INFINITY, f64::min),
        "maximum" => values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        "average" => values.iter().sum::<f64>() / values.len() as f64,
        _ => values.iter().sum(),
    })
}

/// The first day of the cycle a day is in, or of one so many cycles later. A length of none is a month of the calendar.
pub fn cycle_of(field: &Field, day: Date, offset: i64) -> Option<Date> {
    let Some(days) = field.cycle_days.filter(|days| *days > 0) else {
        return day.first_of_month().checked_add(offset.months()).ok();
    };
    let anchor: Date = field.cycle_start.as_deref()?.parse().ok()?;
    let index = i64::from((day - anchor).get_days()).div_euclid(days);
    anchor.checked_add(((index + offset) * days).days()).ok()
}

/// What an empty cell of a new project is made of.
pub fn initial(said: &dyn Fn(&str) -> SharedString) -> Table {
    let stage = |id: &str, color: &str| Choice {
        id: id.into(),
        name: said(id).to_string(),
        color: color.into(),
    };
    Table {
        stages: vec![
            stage(PLANNED, "slate"),
            stage("active", "blue"),
            stage("review", "purple"),
            stage("ready", "teal"),
        ],
        ..Table::default()
    }
}
pub fn empty_view(layout: &str) -> View {
    View {
        layout: layout.into(),
        ..View::default()
    }
}
/// The view once a field is gone.
pub fn without_field(view: &View, id: &str) -> View {
    let mut view = view.clone();
    let mut fields = levels(&view);
    if fields.iter().any(|field| field == id) {
        fields.retain(|field| field != id);
        set_levels(&mut view, fields);
    }
    if let Some(names) = &mut view.column_names {
        names.retain(|name| name.field != id);
    }
    for own in [&mut view.color_by, &mut view.slice_by, &mut view.swimlane] {
        if own.as_deref() == Some(id) {
            *own = None;
        }
    }
    if view.measure.as_deref() == Some(id) {
        (view.measure, view.aggregate) = (None, None);
    }
    view.columns.retain(|one| one.field != id);
    view.sorts.retain(|one| one.field != id);
    view.filters.retain(|one| one.field != id);
    view
}
/// The columns that are shown: the view's own, those that stay first, or what every project begins with.
pub fn columns_of(view: &View, fields: &[Field]) -> Vec<Column> {
    if !view.columns.is_empty() {
        let mut columns = view.columns.clone();
        columns.sort_by_key(|one| !one.pinned.unwrap_or(false));
        return columns;
    }
    ["owner", "due", "state", "priority", "stage"]
        .into_iter()
        .chain(fields.iter().map(|field| field.id.as_str()))
        .map(column)
        .collect()
}
pub fn column(field: &str) -> Column {
    Column {
        field: field.into(),
        ..Column::default()
    }
}
pub fn width_of(column: &Column, field: Option<&Field>) -> f32 {
    if let Some(width) = column.width {
        return width as f32;
    }
    match field.map(|field| field.kind.as_str()) {
        Some("range") => return 206.,
        Some("percent") => return 144.,
        Some(kind) if is_numeric(kind) || kind == "formula" => return 112.,
        Some("rollup" | "lookup") => return 132.,
        _ => {}
    }
    match column.field.as_str() {
        // The page has 200. The letters of the system are a little wider, and a day with its hours has to fit.
        "due" => 212.,
        "owner" => 184.,
        "state" | "priority" => 128.,
        "stage" => 144.,
        _ => 152.,
    }
}
/// The first so many columns stay where they are while the others move under them.
pub fn freeze(columns: &[Column], count: usize) -> Vec<Column> {
    let columns = columns.iter().enumerate();
    columns
        .map(|(at, one)| Column {
            pinned: (at < count).then_some(true),
            ..one.clone()
        })
        .collect()
}
pub fn shifted<T: Clone>(items: &[T], from: usize, to: usize) -> Vec<T> {
    let mut items = items.to_vec();
    let one = items.remove(from);
    items.insert(to.min(items.len()), one);
    items
}
/// The edge of what stays keeps its place when a column crosses it.
pub fn move_column(columns: &[Column], from: usize, to: usize) -> Vec<Column> {
    let stay = columns.iter().filter(|one| one.pinned == Some(true));
    freeze(&shifted(columns, from, to), stay.count())
}

/// Where a change puts a task among the others.
#[derive(Clone, Debug, PartialEq)]
pub enum Put {
    /// Where it is: a change of a cell never moves its task.
    Stay,
    Last,
    Before(String),
}
/// Writes one value into the cells of some tasks. `items` is the order they are shown in without a view's own.
pub fn change_rows(
    work: &Table,
    items: &[String],
    ids: &[String],
    field: &str,
    values: &[String],
    put: &Put,
) -> Table {
    let mut lines: HashMap<&str, Line> = work
        .rows
        .iter()
        .map(|line| (line.task_id.as_str(), line.clone()))
        .collect();
    for id in ids {
        let line = lines.entry(id).or_insert_with(|| Line {
            task_id: id.clone(),
            ..Line::default()
        });
        let first = values.first().cloned();
        match field {
            "priority" => line.priority = first,
            "stage" => line.stage = first,
            "parentTask" => line.parent_task = first,
            "owner" | "" => {}
            _ => {
                line.values.retain(|cell| cell.field_id != field);
                line.values.push(Cell {
                    field_id: field.into(),
                    values: values.to_vec(),
                });
            }
        }
    }
    let present: HashSet<&str> = items.iter().map(String::as_str).collect();
    let extra = work
        .rows
        .iter()
        .map(|line| line.task_id.as_str())
        .filter(|id| !present.contains(id));
    let ordered = items.iter().map(String::as_str).chain(extra);
    let mut take = |id: &str| {
        lines.remove(id).unwrap_or_else(|| Line {
            task_id: id.into(),
            ..Line::default()
        })
    };
    let rows = if *put == Put::Stay {
        ordered.map(&mut take).collect()
    } else {
        let mut rest = ordered
            .filter(|id| !ids.iter().any(|one| one == id))
            .map(&mut take)
            .collect::<Vec<_>>();
        let at = match put {
            Put::Before(id) => rest.iter().position(|line| line.task_id == *id),
            _ => None,
        };
        let at = at.unwrap_or(rest.len());
        let moved = ids.iter().map(|id| take(id)).collect::<Vec<_>>();
        rest.splice(at..at, moved);
        rest
    };
    Table {
        rows,
        ..work.clone()
    }
}
/// What a cell holds by itself, whatever is shown in its place.
pub fn stored(line: Option<&Line>, field: &str) -> Vec<String> {
    let Some(line) = line else { return vec![] };
    match field {
        "stage" => line.stage.iter().cloned().collect(),
        "priority" => line.priority.iter().cloned().collect(),
        "parentTask" => line.parent_task.iter().cloned().collect(),
        _ => line
            .values
            .iter()
            .find(|cell| cell.field_id == field)
            .map(|cell| cell.values.clone())
            .unwrap_or_default(),
    }
}

/// One group of tasks: of the list, a column of the board or a lane across it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    /// A list heading is identified by all its ancestors, even if several values are empty.
    pub path: Vec<(String, String)>,
    pub key: String,
    pub id: String,
    pub name: SharedString,
    pub color: String,
    pub items: Vec<usize>,
}

/// How a day, a span of days and the words of the project are said, by whoever draws.
pub struct Says<'a> {
    pub word: &'a dyn Fn(&str) -> SharedString,
    pub days: &'a dyn Fn(Date, Date) -> String,
}

/// Everything that follows from the plan and the tasks.
#[derive(Clone, Debug, Default)]
pub struct Model {
    lines: HashMap<String, Line>,
    order: HashMap<String, usize>,
    pub fields: Vec<Field>,
    /// The columns there are, with what each is called.
    pub names: Vec<(String, SharedString)>,
    pub headings: HashMap<String, SharedString>,
    /// What tasks can be grouped by.
    pub grouped: Vec<String>,
    options: HashMap<String, Vec<Choice>>,
    /// Who takes part, the direct ones first.
    pub people: Vec<(String, String)>,
    pub blocked: HashSet<String>,
    /// How many subtasks a task has, and how many of them are done.
    pub progress: HashMap<String, (usize, usize)>,
    children: HashMap<String, Vec<String>>,
    /// The cycle before, the present one and the next, of each field of cycles.
    pub relative: HashMap<String, [String; 3]>,
    milestones: HashMap<String, Vec<String>>,
    completed: HashMap<String, String>,
    planned: bool,
    me: String,
    today: Option<Date>,
}
impl Model {
    pub fn new(
        goal: &Project,
        work: &Table,
        tasks: &[Item],
        says: &Says,
        me: &str,
        today: Date,
    ) -> Self {
        let word = says.word;
        let mut model = Self {
            lines: work
                .rows
                .iter()
                .map(|line| (line.task_id.clone(), line.clone()))
                .collect(),
            order: work
                .rows
                .iter()
                .enumerate()
                .map(|(at, line)| (line.task_id.clone(), at))
                .collect(),
            fields: work.fields.clone(),
            planned: work.stages.iter().any(|stage| stage.id == PLANNED),
            me: me.into(),
            today: Some(today),
            ..Self::default()
        };
        let own = COLUMNS.map(|id| (id.to_owned(), word(id)));
        let named = work
            .fields
            .iter()
            .map(|field| (field.id.clone(), field.name.clone().into()));
        model.names = own.into_iter().chain(named).collect();
        for line in &work.rows {
            if let Some(parent) = &line.parent_task {
                let children = model.children.entry(parent.clone()).or_default();
                children.push(line.task_id.clone());
            }
        }
        let done: HashSet<&str> = tasks
            .iter()
            .filter(|task| task.done())
            .map(|task| task.id.as_str())
            .collect();
        for (parent, children) in &model.children {
            let finished = children.iter().filter(|id| done.contains(id.as_str()));
            let count = (finished.count(), children.len());
            model.progress.insert(parent.clone(), count);
        }
        for binding in &goal.bindings {
            let at = binding.task_schedule.as_ref();
            if let Some(at) = at.and_then(|task| task.completed_at.as_deref()) {
                let day = at.get(..10).unwrap_or(at).to_owned();
                model.completed.insert(binding.resource.id.clone(), day);
            }
        }
        model.people = people(goal);
        let plan = goal.plan.as_ref();
        for link in plan.into_iter().flat_map(|plan| &plan.dependencies) {
            let waits = tasks
                .iter()
                .any(|task| task.id == link.before && !task.done());
            if waits {
                model.blocked.insert(link.after.clone());
            }
        }
        for mark in plan.into_iter().flat_map(|plan| &plan.milestones) {
            for id in &mark.task_ids {
                let marks = model.milestones.entry(id.clone()).or_default();
                marks.push(mark.id.clone());
            }
        }
        model.offer(goal, work, tasks, says, today);
        let own = ["stage", "priority", "owner", "state", "parentTask"];
        let fields = work.fields.iter().filter(|field| {
            ["single", "cycle", "person", "checkbox"].contains(&field.kind.as_str())
        });
        let fields = fields.map(|field| field.id.clone());
        model.grouped = own.map(str::to_owned).into_iter().chain(fields).collect();
        model
    }
    /// What each column can hold, where that is one of a few things.
    fn offer(&mut self, goal: &Project, work: &Table, tasks: &[Item], says: &Says, today: Date) {
        let word = says.word;
        let choice = |id: &str, name: &str, color: &str| Choice {
            id: id.into(),
            name: name.into(),
            color: color.into(),
        };
        let named = |some: &[(&str, &str)]| {
            let some = some.iter();
            some.map(|(id, color)| choice(id, &word(id), color))
                .collect::<Vec<_>>()
        };
        let parents = tasks
            .iter()
            .map(|task| choice(&task.id, &task.title, "blue"))
            .collect::<Vec<_>>();
        let mut owners = self.people.clone();
        for who in tasks.iter().filter_map(|task| task.assignee.as_ref()) {
            match owners.iter_mut().find(|(id, _)| *id == who.id) {
                _ if who.id.is_empty() || who.name.is_empty() => {}
                Some((_, name)) => name.clone_from(&who.name),
                None => owners.push((who.id.clone(), who.name.clone())),
            }
        }
        let of = |people: &[(String, String)]| {
            let people = people.iter();
            people
                .map(|(id, name)| choice(id, name, "slate"))
                .collect::<Vec<_>>()
        };
        let plan = goal.plan.as_ref();
        let marks = plan.into_iter().flat_map(|plan| &plan.milestones);
        let mut options = HashMap::from([
            ("parentTask".to_owned(), parents.clone()),
            ("stage".to_owned(), work.stages.clone()),
            (
                "priority".to_owned(),
                named(&[("high", "red"), ("medium", "orange"), ("low", "blue")]),
            ),
            (
                "state".to_owned(),
                named(&[
                    ("open", "blue"),
                    ("late", "red"),
                    ("done", "green"),
                    ("pending", "yellow"),
                    ("event", "purple"),
                ]),
            ),
            ("owner".to_owned(), of(&owners)),
            (
                "milestone".to_owned(),
                marks
                    .map(|mark| choice(&mark.id, &mark.title, "purple"))
                    .collect(),
            ),
            (
                "blocked".to_owned(),
                named(&[("yes", "orange"), ("no", "slate")]),
            ),
        ]);
        for field in &work.fields {
            let some = match field.kind.as_str() {
                "relation" => parents.clone(),
                "cycle" => self.cycles(field, says, today),
                "single" | "multiple" => field.options.clone(),
                "person" | "people" => of(&self.people),
                "file" => goal
                    .bindings
                    .iter()
                    .filter(|one| one.resource.r#type == crate::sources::FILE)
                    .filter_map(|one| {
                        Some(choice(&one.resource.id, one.title.as_deref()?, "slate"))
                    })
                    .collect(),
                "checkbox" => vec![
                    choice("1", &word("yes"), "green"),
                    choice("0", &word("no"), "slate"),
                ],
                _ => continue,
            };
            options.insert(field.id.clone(), some);
        }
        for field in work.fields.iter().filter(|field| field.kind == "lookup") {
            let source = field.source_field.as_ref().and_then(|id| options.get(id));
            if let Some(source) = source.cloned() {
                options.insert(field.id.clone(), source);
            }
        }
        self.options = options;
    }
    fn cycles(&mut self, field: &Field, says: &Says, today: Date) -> Vec<Choice> {
        let Some(current) = cycle_of(field, today, 0) else {
            return vec![];
        };
        let near = [-1, 0, 1].map(|offset| cycle_of(field, today, offset).unwrap_or(current));
        let near = near.map(|day| day.to_string());
        self.relative.insert(field.id.clone(), near);
        let around = (-4..=8).filter_map(|offset| cycle_of(field, today, offset));
        let used = self.lines.keys().filter_map(|id| {
            let used = self.raw(id, &field.id);
            used.first()?.parse::<Date>().ok()
        });
        let mut starts = around.chain(used).collect::<Vec<_>>();
        starts.sort_unstable();
        starts.dedup();
        let starts = starts.into_iter().map(|start| {
            let end = cycle_of(field, start, 1).and_then(|end| end.yesterday().ok());
            let span = (says.days)(start, end.unwrap_or(start));
            let is_now = start == current;
            Choice {
                id: start.to_string(),
                name: if is_now {
                    format!("{} \u{b7} {span}", (says.word)("current"))
                } else {
                    span
                },
                color: if is_now { "blue" } else { "slate" }.into(),
            }
        });
        starts.collect()
    }

    pub fn line(&self, id: &str) -> Option<&Line> {
        self.lines.get(id)
    }
    pub fn field(&self, id: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.id == id)
    }
    /// The kind of a column: of a field of the project's own, or the column itself.
    pub fn kind<'a>(&'a self, id: &'a str) -> &'a str {
        self.field(id).map_or(id, |field| field.kind.as_str())
    }
    pub fn name(&self, id: &str) -> SharedString {
        if let Some(heading) = self.headings.get(id) {
            return heading.clone();
        }
        let name = self.names.iter().find(|(one, _)| one == id);
        name.map(|(_, name)| name.clone()).unwrap_or_default()
    }
    pub fn has(&self, id: &str) -> bool {
        self.names.iter().any(|(one, _)| one == id)
    }
    pub fn options(&self, id: &str) -> Option<&[Choice]> {
        self.options.get(id).map(Vec::as_slice)
    }
    pub fn option(&self, id: &str, value: &str) -> Option<&Choice> {
        self.options(id)?.iter().find(|one| one.id == value)
    }
    pub fn person(&self, id: &str) -> bool {
        self.people.iter().any(|(one, _)| one == id)
    }
    /// What a filter can ask for.
    pub fn filterable(&self) -> Vec<(String, SharedString)> {
        let fits = |id: &str| id != "parentTask" && !["file", "relation"].contains(&self.kind(id));
        let names = self.names.iter().filter(|(id, _)| fits(id));
        names.map(|(id, _)| (id.clone(), self.name(id))).collect()
    }

    fn raw(&self, id: &str, key: &str) -> &[String] {
        let own = self.lines.get(id).and_then(|line| {
            let cell = line.values.iter().find(|cell| cell.field_id == key);
            cell.map(|cell| cell.values.as_slice())
        });
        let of = || self.field(key)?.defaults.as_deref();
        own.or_else(of).unwrap_or_default()
    }
    /// A field of the project's own. What is reckoned reads other cells as they are and never another reckoning.
    fn own(&self, id: &str, key: &str) -> Vec<String> {
        let Some(field) = self.field(key).filter(|field| is_computed(&field.kind)) else {
            return self.raw(id, key).to_vec();
        };
        let Some(source) = &field.source_field else {
            return self.raw(id, key).to_vec();
        };
        let operand = field.operand.as_deref().unwrap_or_default();
        let number = |task: &str, key: &str| -> Option<f64> {
            let text = self.raw(task, key).first()?.trim();
            if text.is_empty() {
                Some(0.)
            } else {
                text.parse().ok()
            }
        };
        let result = match field.kind.as_str() {
            "formula" => {
                let pair = number(id, source).zip(number(id, operand));
                pair.and_then(|(a, b)| match field.operation.as_deref() {
                    Some("add") => Some(a + b),
                    Some("subtract") => Some(a - b),
                    Some("multiply") => Some(a * b),
                    Some("divide") if b != 0. => Some(a / b),
                    _ => None,
                })
            }
            "lookup" => {
                let target = if operand == "parentTask" {
                    self.lines.get(id).and_then(|line| line.parent_task.clone())
                } else {
                    self.raw(id, operand).first().cloned()
                };
                return target.map_or(vec![], |target| self.raw(&target, source).to_vec());
            }
            _ => {
                let none = vec![];
                let targets = if operand == "children" {
                    self.children.get(id).unwrap_or(&none).as_slice()
                } else {
                    self.raw(id, operand)
                };
                let numbers = targets
                    .iter()
                    .filter(|task| !self.raw(task, source).is_empty())
                    .map(|task| number(task, source).unwrap_or(f64::NAN))
                    .collect::<Vec<_>>();
                aggregate(field.operation.as_deref().unwrap_or_default(), &numbers)
            }
        };
        let result = result.filter(|number| number.is_finite());
        result
            .map(|number| number.to_string())
            .into_iter()
            .collect()
    }
    /// What stands in a cell: ids where there is a choice, and plain words, days and numbers elsewhere.
    pub fn values(&self, item: &Item, key: &str) -> Vec<String> {
        let line = self.lines.get(&item.id);
        let day = |at: &Option<String>| {
            let day = at.as_deref().map(|at| at.get(..10).unwrap_or(at));
            day.map(str::to_owned).into_iter().collect()
        };
        let one = |value: &str| vec![value.to_owned()];
        match key {
            "title" => one(&item.title),
            "id" => one(&item.id),
            "state" => one(match item.status.as_str() {
                _ if item.kind == Kind::Event => "event",
                "open" if item.overdue => "late",
                "" => "open",
                status => status,
            }),
            "owner" => {
                let who = item.assignee.iter().filter(|who| !who.id.is_empty());
                who.map(|who| who.id.clone()).collect()
            }
            "author" => {
                let who = item.creator.iter();
                who.map(|who| {
                    if who.name.is_empty() {
                        who.id.clone()
                    } else {
                        who.name.clone()
                    }
                })
                .collect()
            }
            "createdAt" => day(&item.created),
            "updated" => day(&item.updated),
            "due" => item.due_date.iter().cloned().collect(),
            "milestone" => self.milestones.get(&item.id).cloned().unwrap_or_default(),
            "blocked" if item.kind != Kind::Task => vec![],
            "blocked" => one(if self.blocked.contains(&item.id) {
                "yes"
            } else {
                "no"
            }),
            "stage" => match line.and_then(|line| line.stage.as_deref()) {
                Some(stage) => one(stage),
                None if item.kind == Kind::Task && self.planned => one(PLANNED),
                None => vec![],
            },
            "parentTask" => line
                .and_then(|line| line.parent_task.clone())
                .into_iter()
                .collect(),
            "children" => match self.progress.get(&item.id) {
                Some((done, all)) => vec![format!("{done}/{all}")],
                None => vec![],
            },
            "completedAt" => self.completed.get(&item.id).cloned().into_iter().collect(),
            "priority" => line
                .and_then(|line| line.priority.clone())
                .into_iter()
                .collect(),
            _ if item.kind == Kind::Task => self.own(&item.id, key),
            _ => vec![],
        }
    }
    /// The same in words, as somebody copies it.
    pub fn text(&self, item: &Item, key: &str) -> String {
        let values = self.values(item, key).into_iter().map(|value| {
            let name = self.option(key, &value).map(|one| one.name.clone());
            name.unwrap_or(value)
        });
        let between = if self.kind(key) == "range" {
            " \u{2013} "
        } else {
            ", "
        };
        values.collect::<Vec<_>>().join(between)
    }

    fn compare(&self, key: &str, a: &str, b: &str) -> Ordering {
        let field = self.field(key);
        let source = field
            .filter(|field| field.kind == "lookup")
            .and_then(|field| self.field(field.source_field.as_deref()?));
        let kind = source.or(field).map_or("", |field| field.kind.as_str());
        if is_numeric(kind) || kind == "rollup" || kind == "formula" {
            let (a, b) = (a.parse::<f64>(), b.parse::<f64>());
            return match (a, b) {
                (Ok(a), Ok(b)) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
                _ => Ordering::Equal,
            };
        }
        let at = |id: &str| {
            let all = self.options(key)?;
            all.iter().position(|one| one.id == id)
        };
        if self.options(key).is_some() && key != "owner" {
            return at(a).cmp(&at(b));
        }
        let name = |id: &str| {
            let own = self.option(key, id).map(|one| one.name.clone());
            own.unwrap_or_else(|| id.to_owned())
        };
        in_words(&name(a), &name(b))
    }
    /// Whether a task belongs to a view.
    pub fn matches(&self, item: &Item, view: &View) -> bool {
        let term = view.query.trim().to_lowercase();
        let named = |text: &str| text.to_lowercase().contains(&term);
        if !term.is_empty() && !named(&item.title) && !named(&item.id) {
            return false;
        }
        let in_scope = match view.scope.as_str() {
            "open" => item.kind == Kind::Task && !item.done(),
            "task" => item.kind == Kind::Task,
            "event" => item.kind == Kind::Event,
            _ => true,
        };
        if !in_scope {
            return false;
        }
        let mut tests = view.filters.iter();
        match view.any && !view.filters.is_empty() {
            true => tests.any(|one| self.passes(item, one)),
            false => tests.all(|one| self.passes(item, one)),
        }
    }
    /// What a filter means now: "me" and "this cycle" are somebody and some days.
    pub fn resolved<'a>(&'a self, field: &str, value: &'a str) -> &'a str {
        if field == "owner" && value == "@me" {
            return &self.me;
        }
        let near = self.relative.get(field);
        let near = near.and_then(|[previous, current, next]| match value {
            "@previous" => Some(previous),
            "@current" => Some(current),
            "@next" => Some(next),
            _ => None,
        });
        near.map_or(value, String::as_str)
    }
    fn passes(&self, item: &Item, Filter { field, op, value }: &Filter) -> bool {
        let value = self.resolved(field, value);
        let raw = self.values(item, field);
        let today = self.today.map(|day| day.to_string()).unwrap_or_default();
        match op.as_str() {
            "empty" => raw.is_empty(),
            "filled" => !raw.is_empty(),
            "today" => raw.contains(&today),
            "inWeek" => {
                let end = self.today.map(|day| day.saturating_add(7.days()));
                let end = end.map(|day| day.to_string()).unwrap_or_default();
                raw.iter().any(|one| *one >= today && *one < end)
            }
            "not" => !raw.iter().any(|one| one == value),
            "contains" => {
                let value = value.to_lowercase();
                raw.iter().any(|one| one.to_lowercase().contains(&value))
            }
            "before" => raw
                .iter()
                .any(|one| self.compare(field, one, value).is_lt()),
            "after" => raw
                .iter()
                .any(|one| self.compare(field, one, value).is_gt()),
            _ => raw.iter().any(|one| one == value),
        }
    }
    /// The tasks of a view in its order. Without one of its own they stand as somebody moved them, and what is done
    /// comes last.
    pub fn sorted(&self, items: &[Item], view: &View) -> Vec<Item> {
        let mut found = items
            .iter()
            .filter(|item| self.matches(item, view))
            .cloned()
            .collect::<Vec<_>>();
        let place = |item: &Item| self.order.get(&item.id).copied().unwrap_or(usize::MAX);
        found.sort_by(|a, b| {
            for Sort { field, desc } in &view.sorts {
                let (one, other) = (self.values(a, field), self.values(b, field));
                match (one.first(), other.first()) {
                    (None, None) => {}
                    (Some(_), None) => return Ordering::Less,
                    (None, Some(_)) => return Ordering::Greater,
                    (Some(one), Some(other)) => {
                        let order = self.compare(field, one, other);
                        if order.is_ne() {
                            return if *desc { order.reverse() } else { order };
                        }
                    }
                }
            }
            let order = place(a).cmp(&place(b));
            order.then(a.done().cmp(&b.done()))
        });
        found
    }
    pub fn color(&self, item: &Item, view: &View) -> Option<String> {
        let by = view.color_by.as_deref()?;
        let value = self.values(item, by).into_iter().next()?;
        Some(self.option(by, &value)?.color.clone())
    }
    /// Whether a task can stand under another: not under itself, nor under what stands under it.
    pub fn can_parent(&self, id: &str, parent: &str) -> bool {
        let mut next = Some(parent);
        let mut steps = 0;
        while let Some(one) = next {
            if one == id || steps > self.lines.len() {
                return false;
            }
            steps += 1;
            next = self
                .lines
                .get(one)
                .and_then(|line| line.parent_task.as_deref());
        }
        true
    }

    /// The tasks by what stands in one of their cells. The columns of a board are there without a task as well, where
    /// one can be put into them.
    pub fn groups(
        &self,
        items: &[Item],
        by: &str,
        hidden: &[String],
        board: bool,
        ungrouped: SharedString,
    ) -> Vec<Group> {
        let group = |one: &Choice| Group {
            id: one.id.clone(),
            name: one.name.clone().into(),
            color: one.color.clone(),
            ..Group::default()
        };
        let other = Group {
            id: String::new(),
            name: ungrouped,
            color: "slate".into(),
            ..Group::default()
        };
        let mut groups = vec![other];
        groups.extend(self.options(by).unwrap_or_default().iter().map(group));
        let indices: HashMap<_, _> = groups
            .iter()
            .enumerate()
            .map(|(i, g)| (g.id.clone(), i))
            .collect();
        for (at, item) in items.iter().enumerate() {
            let value = self.values(item, by).into_iter().next();
            let own = value.and_then(|value| indices.get(&value).copied());
            groups[own.unwrap_or(0)].items.push(at);
        }
        let near = self.relative.get(by);
        groups.retain(|one| {
            let stands = board
                && match by {
                    "owner" => self.person(&one.id),
                    "parentTask" => false,
                    "state" => ["open", "done"].contains(&one.id.as_str()),
                    _ => !one.id.is_empty() && near.is_none_or(|near| near.contains(&one.id)),
                };
            !hidden.contains(&one.id) && (!one.items.is_empty() || stands)
        });
        groups
    }
}

/// Who takes part. The server leaves the direct ones out of the team it adds.
pub fn people(goal: &Project) -> Vec<(String, String)> {
    let said = |id: &String, name: &Option<String>, email: &Option<String>| {
        let name = name.clone().filter(|name| !name.is_empty());
        let name = name.or_else(|| email.clone().filter(|email| !email.is_empty()));
        (id.clone(), name.unwrap_or_else(|| id.clone()))
    };
    let own = goal.participants.iter();
    let own = own.map(|one| said(&one.user_id, &one.name, &one.email));
    let team = goal.team_members.iter().flatten();
    let team = team.map(|one| said(&one.user_id, &one.name, &one.email));
    let mut all: Vec<(String, String)> = vec![];
    for (id, name) in own.chain(team) {
        match all.iter_mut().find(|(one, _)| *one == id) {
            Some((_, known)) => *known = name,
            None => all.push((id, name)),
        }
    }
    if !goal.owner_id.is_empty() && !all.iter().any(|(id, _)| *id == goal.owner_id) {
        all.push((goal.owner_id.clone(), goal.owner_id.clone()));
    }
    all
}

/// One line of the list: which task it is, how deep it stands, and whether others stand under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    pub item: usize,
    pub depth: usize,
    pub branch: bool,
}
/// Puts the subtasks under their tasks, each in the order of the view. One whose task is not shown stands by itself.
pub fn outline(
    model: &Model,
    items: &[Item],
    of: &[usize],
    by: &str,
    folded: &HashSet<String>,
) -> Vec<Stands> {
    let present: HashMap<&str, usize> = of
        .iter()
        .filter(|at| items[**at].kind == Kind::Task)
        .map(|at| (items[*at].id.as_str(), *at))
        .collect();
    let mut under: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut roots = vec![];
    for at in of {
        let item = &items[*at];
        let parent = Some(item)
            .filter(|item| item.kind == Kind::Task && by != "parentTask")
            .and_then(|item| model.line(&item.id)?.parent_task.as_deref())
            .and_then(|parent| present.get(parent));
        match parent {
            Some(parent) => under.entry(*parent).or_default().push(*at),
            None => roots.push(*at),
        }
    }
    let mut lines = vec![];
    let mut stack = roots
        .into_iter()
        .rev()
        .map(|at| (at, 0))
        .collect::<Vec<_>>();
    while let Some((at, depth)) = stack.pop() {
        let below = under.get(&at);
        lines.push(Stands {
            item: at,
            depth,
            branch: below.is_some(),
        });
        if let Some(below) = below.filter(|_| !folded.contains(&items[at].id)) {
            stack.extend(below.iter().rev().map(|at| (*at, depth + 1)));
        }
    }
    lines
}

/// The order of words as people sort them: without regard to capitals, and numbers by what they count.
fn in_words(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut a, mut b) = (a.as_str(), b.as_str());
    loop {
        let cut = |text: &str| {
            let is_digit = text.starts_with(|one: char| one.is_ascii_digit());
            let end = text.find(|one: char| one.is_ascii_digit() != is_digit);
            (is_digit, end.unwrap_or(text.len()))
        };
        if a.is_empty() || b.is_empty() {
            return a.len().cmp(&b.len());
        }
        let ((a_digit, a_end), (b_digit, b_end)) = (cut(a), cut(b));
        let (one, other) = (&a[..a_end], &b[..b_end]);
        let order = if a_digit && b_digit {
            let bare = |text: &str| text.trim_start_matches('0').to_owned();
            let (one, other) = (bare(one), bare(other));
            one.len().cmp(&other.len()).then_with(|| one.cmp(&other))
        } else {
            one.cmp(other)
        };
        if order.is_ne() {
            return order;
        }
        (a, b) = (&a[a_end..], &b[b_end..]);
    }
}

#[cfg(test)]
mod tests;
