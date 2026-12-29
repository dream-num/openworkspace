//! What a task has to have before it may go to a stage. The page's form is `RuleEditor` in `ProjectProgress.tsx`.

use std::collections::HashSet;

use gpui::{
    App, AppContext, Context, Div, Entity, EventEmitter, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, WindowExt, button::ButtonVariants};
use ows_api::projects::project_get::{Gate, Project};
use ows_ui::{
    Calls, MEDIUM, Named, Paints, Sides, Words,
    checkbox::Checkbox,
    cut::cut,
    fields::panel,
    look::over,
    parts::{Worded, bare, column, field, pointed, quiet, row, small_button},
    pick::choice_line,
};
use serde_json::json;

use crate::{
    fold::{fold, wrong},
    goal::{Goal, Update},
    sources::REQUEST,
    work::{
        label,
        model::{self, PLANNED, Table, is_computed, people},
        tone::dot,
    },
};

const WIDE: f32 = 560.;
/// A value, how it is called, and whether it only shows.
type Choice = (String, SharedString, bool);

/// The rules of a project as they are saved.
pub fn gates(goal: &Project) -> &[Gate] {
    let table = goal.plan.as_ref().and_then(|plan| plan.work.as_ref());
    table
        .and_then(|table| table.gates.as_deref())
        .unwrap_or_default()
}
/// Whether a task can go anywhere from where it begins.
pub fn has_stages(goal: &Project) -> bool {
    let table = goal.plan.as_ref().and_then(|plan| plan.work.as_ref());
    table.is_none_or(|table| table.stages.iter().any(|stage| stage.id != PLANNED))
}

/// Opens the rules at the ones of a stage, or as a whole.
pub fn open(goal: &Entity<Goal>, stage: Option<String>, window: &mut Window, cx: &mut App) {
    let editor = cx.new(|cx| Editor::new(goal.clone(), stage, cx));
    let saved = window.subscribe(&editor, cx, |_, _: &Saved, window, cx| {
        window.close_dialog(cx);
    });
    editor.update(cx, |editor, _| editor._closes = Some(saved));
    let title = |cx: &App| cx.text("projects.updates.rules");
    panel(title, WIDE, editor, window, cx);
}

/// The rules were saved.
pub struct Saved;

fn is_of(gate: &Gate, stage: &str, task: &str) -> bool {
    gate.stage == stage && gate.task_id.as_deref().unwrap_or_default() == task
}
fn is_empty(gate: &Gate) -> bool {
    let words = [&gate.field, &gate.owner, &gate.approval, &gate.from];
    words.iter().all(|one| one.is_none())
        && gate.dependencies != Some(true)
        && gate.required.as_ref().is_none_or(Vec::is_empty)
}
/// The rules with this one instead of the one for the same stage and task. One that asks for nothing goes.
fn put(gates: &[Gate], gate: Gate) -> Vec<Gate> {
    let task = gate.task_id.clone().unwrap_or_default();
    let others = gates.iter().filter(|one| !is_of(one, &gate.stage, &task));
    let mut next = others.cloned().collect::<Vec<_>>();
    if !is_empty(&gate) {
        next.push(gate);
    }
    next
}

pub struct Editor {
    goal: Entity<Goal>,
    /// The stage whose rule is shown, and the only task it is for.
    stage: Option<String>,
    task: String,
    /// The rules as they were changed here, and the version that began with.
    draft: Option<(i64, Vec<Gate>)>,
    lists_fields: bool,
    busy: bool,
    error: Option<SharedString>,
    _closes: Option<Subscription>,
    _heard: Subscription,
}
impl EventEmitter<Saved> for Editor {}
impl Editor {
    pub fn new(goal: Entity<Goal>, stage: Option<String>, cx: &mut Context<Self>) -> Self {
        let record = goal.read(cx).ready();
        let first = record.and_then(|record| gates(&record).first().cloned());
        let first = first.unwrap_or_default();
        Self {
            _heard: cx.observe(&goal, |_, _, cx| cx.notify()),
            goal,
            stage: stage.or(Some(first.stage).filter(|stage| !stage.is_empty())),
            task: first.task_id.unwrap_or_default(),
            draft: None,
            lists_fields: false,
            busy: false,
            error: None,
            _closes: None,
        }
    }
    fn table(record: &Project, cx: &App) -> Table {
        let table = record.plan.as_ref().and_then(|plan| plan.work.clone());
        table.unwrap_or_else(|| model::initial(&|id| label(id, cx)))
    }
    fn change(&mut self, gate: Gate, cx: &mut Context<Self>) {
        let Some(record) = self.goal.read(cx).ready() else {
            return;
        };
        let (version, before) = match self.draft.take() {
            Some(draft) => draft,
            None => (record.version, gates(&record).to_vec()),
        };
        self.draft = Some((version, put(&before, gate)));
        cx.notify();
    }
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let record = self.goal.read(cx).ready();
        let Some((record, (version, gates))) = record.zip(self.draft.clone()) else {
            return;
        };
        if self.busy {
            return;
        }
        let mut table = Self::table(&record, cx);
        table.gates = Some(gates);
        let input = json!({ "projectId": record.id, "expectedVersion": version, "work": table });
        (self.busy, self.error) = (true, None);
        cx.notify();
        cx.call_in::<Update>(window, input, |this, answer, _, cx| {
            this.busy = false;
            match answer {
                Ok(_) => {
                    this.draft = None;
                    cx.emit(Saved);
                }
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            this.goal.update(cx, |goal, cx| goal.saved(cx));
            cx.notify();
        });
    }
    /// One of the choices of a rule. `set` puts the chosen value into it.
    fn draw_choice(
        &self,
        name: &'static str,
        title: SharedString,
        (rule, value): (&Gate, &Option<String>),
        offered: Vec<Choice>,
        set: fn(&mut Gate, Option<String>),
        cx: &mut Context<Self>,
    ) -> Div {
        let none = (String::new(), label("none", cx), false);
        let choices = std::iter::once(none).chain(offered).collect();
        let (this, rule) = (cx.entity(), rule.clone());
        let choose = move |value: String, _: &mut Window, cx: &mut App| {
            let mut rule = rule.clone();
            set(&mut rule, Some(value).filter(|value| !value.is_empty()));
            this.update(cx, |this, cx| this.change(rule, cx));
        };
        let value = value.clone().unwrap_or_default();
        let line = choice_line(name, title.clone(), &value, choices, self.busy, choose);
        field(title, line, cx).flex_1().min_w(px(200.))
    }
    fn draw_target(
        &self,
        table: &Table,
        gates: &[Gate],
        stage: &str,
        tasks: &[Choice],
        cx: &mut Context<Self>,
    ) -> Div {
        let marked = |name: &str, is_set: bool| {
            let mark = if is_set { " \u{2713}" } else { "" };
            SharedString::from(format!("{name}{mark}"))
        };
        let with = gates.iter().map(|gate| gate.stage.as_str());
        let with = with.collect::<HashSet<_>>();
        let stages = table.stages.iter().filter(|one| one.id != PLANNED);
        let stages = stages.map(|one| {
            let name = marked(&one.name, with.contains(one.id.as_str()));
            (one.id.clone(), name, false)
        });
        let half = |title: SharedString, line: Div, cx: &App| {
            field(title, line, cx).flex_1().min_w(px(200.))
        };
        // Another rule would throw away what is chosen in this one.
        let holds = self.draft.is_some();
        let this = cx.entity();
        let title = cx.text("projects.updates.destination");
        let choose = move |stage: String, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.stage = Some(stage);
                cx.notify();
            });
        };
        let stage_line = choice_line(
            "rule-stage",
            title.clone(),
            &stage.to_owned(),
            stages.collect(),
            holds,
            choose,
        );
        let only = (!tasks.is_empty()).then(|| {
            let is_set = |task: &str| gates.iter().any(|gate| is_of(gate, stage, task));
            let all = marked(&label("allTasks", cx), is_set(""));
            let some = tasks.iter().map(|(id, title, _)| {
                let name = marked(title, is_set(id));
                (id.clone(), name, false)
            });
            let choices = std::iter::once((String::new(), all, false)).chain(some);
            let (this, title) = (cx.entity(), label("onlyTask", cx));
            let choose = move |task: String, _: &mut Window, cx: &mut App| {
                this.update(cx, |this, cx| {
                    this.task = task;
                    cx.notify();
                });
            };
            let line = choice_line(
                "rule-task",
                title.clone(),
                &self.target(tasks),
                choices.collect(),
                holds,
                choose,
            );
            half(title, line, cx)
        });
        row()
            .flex_wrap()
            .items_start()
            .gap(px(16.))
            .child(half(title, stage_line, cx))
            .children(only)
    }
    /// The task the rule is for. One that is gone leaves the rule of all.
    fn target(&self, tasks: &[Choice]) -> String {
        let known = tasks.iter().any(|(id, ..)| *id == self.task);
        if known {
            self.task.clone()
        } else {
            String::new()
        }
    }
    fn draw_needs(&self, rule: &Gate, table: &Table, cx: &mut Context<Self>) -> Option<Div> {
        if table.fields.is_empty() {
            return None;
        }
        let required = rule.required.clone().unwrap_or_default();
        let this = cx.entity();
        let turn = move |_: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.lists_fields = !this.lists_fields;
                cx.notify();
            });
        };
        let words = format!("{} \u{b7} {}", label("requiredFields", cx), required.len());
        let line = fold("rule-fields", words, self.lists_fields, turn, cx)
            .text_color(cx.paint().primary)
            .named("rule-fields");
        let fields = table.fields.iter().filter(|one| !is_computed(&one.kind));
        let ticks = fields.map(|one| {
            let (id, rule) = (one.id.clone(), rule.clone());
            let tick = Checkbox::new(SharedString::from(format!("needs {id}")))
                .label(one.name.clone())
                .checked(required.contains(&id))
                .disabled(self.busy)
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    let mut rule = rule.clone();
                    let all = rule.required.get_or_insert_default();
                    all.retain(|one| *one != id);
                    if *on {
                        all.push(id.clone());
                    }
                    this.change(rule, cx);
                }));
            pointed(tick, format!("rule needs {}", one.name)).into_any_element()
        });
        let ticks = self.lists_fields.then(|| ticks.collect::<Vec<_>>());
        Some(
            column()
                .w_full()
                .gap(px(8.))
                .child(line)
                .children(ticks.into_iter().flatten()),
        )
    }
    fn draw_rule(
        &self,
        record: &Project,
        table: &Table,
        rule: &Gate,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let named = |id: &str, name: &str| (id.to_owned(), SharedString::from(name.to_owned()));
        let open = |(id, name): (String, SharedString)| (id, name, false);
        let all = people(record);
        let all = all.iter().map(|(id, name)| open(named(id, name)));
        let owner = self.draw_choice(
            "rule-owner",
            cx.text("projects.updates.contact"),
            (rule, &rule.owner),
            all.collect(),
            |rule, value| rule.owner = value,
            cx,
        );
        let files = table.fields.iter().filter(|one| one.kind == "file");
        let files = files.map(|one| open(named(&one.id, &one.name)));
        let files = files.collect::<Vec<_>>();
        let file = (!files.is_empty() || rule.field.is_some()).then(|| {
            self.draw_choice(
                "rule-file",
                label("file", cx),
                (rule, &rule.field),
                files,
                |rule, value| rule.field = value,
                cx,
            )
        });
        let asked = record.bindings.iter();
        let asked = asked.filter(|one| one.resource.r#type == REQUEST);
        let mut asked = asked
            .map(|one| {
                let title = one.title.as_deref().unwrap_or_default();
                open(named(&one.resource.id, title))
            })
            .collect::<Vec<_>>();
        if let Some(id) = &rule.approval
            && !asked.iter().any(|(one, ..)| one == id)
        {
            asked.insert(0, (id.clone(), cx.text("projects.brief.partial"), true));
        }
        let approval = (!asked.is_empty()).then(|| {
            self.draw_choice(
                "rule-approval",
                cx.text("projects.nav.approvals"),
                (rule, &rule.approval),
                asked,
                |rule, value| rule.approval = value,
                cx,
            )
        });
        let others = table.stages.iter().filter(|one| one.id != rule.stage);
        let from = self.draw_choice(
            "rule-from",
            label("from", cx),
            (rule, &rule.from),
            others.map(|one| open(named(&one.id, &one.name))).collect(),
            |rule, value| rule.from = value,
            cx,
        );
        let waits = rule.dependencies == Some(true);
        let changed = rule.clone();
        let tick = Checkbox::new("rule-before")
            .label(cx.text("projects.updates.predecessors"))
            .checked(waits)
            .disabled(self.busy)
            .on_click(cx.listener(move |this, on: &bool, _, cx| {
                let mut rule = changed.clone();
                rule.dependencies = Some(*on);
                this.change(rule, cx);
            }));
        let stage = table.stages.iter().find(|one| one.id == rule.stage);
        let head = stage.map(|stage| {
            row()
                .gap(px(8.))
                .font_weight(MEDIUM)
                .child(dot(&stage.color, cx))
                .child(div().min_w_0().truncate().child(cut(&stage.name)))
        });
        let is_set = waits || rule.required.as_ref().is_some_and(|all| !all.is_empty());
        let line = if is_set {
            over(paint.primary, 0.45, paint.outline_variant)
        } else {
            paint.outline_variant
        };
        column()
            .px(px(16.))
            .py(px(12.))
            .gap(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(line)
            .children(head)
            .child(
                row()
                    .flex_wrap()
                    .items_start()
                    .gap(px(12.))
                    .child(owner)
                    .children(file)
                    .children(approval)
                    .child(from),
            )
            .child(pointed(tick, "rule-before"))
            .children(self.draw_needs(rule, table, cx))
    }
    fn draw_foot(&self, cx: &mut Context<Self>) -> Div {
        row()
            .justify_to_end()
            .gap(px(8.))
            .child(
                bare(small_button("rule-cancel"), cx)
                    .worded(label("cancel", cx))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        (this.draft, this.error) = (None, None);
                        cx.notify();
                    }))
                    .named("rule-cancel"),
            )
            .child(
                small_button("rule-save")
                    .primary()
                    .worded(label("save", cx))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .named("rule-save"),
            )
    }
}
impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(record) = self.goal.read(cx).ready() else {
            return column();
        };
        let table = Self::table(&record, cx);
        let stages = || table.stages.iter().filter(|one| one.id != PLANNED);
        let wanted = self.stage.as_ref();
        let stage = stages().find(|one| Some(&one.id) == wanted);
        let Some(stage) = stage.or_else(|| stages().next()) else {
            return column();
        };
        let gates = match &self.draft {
            Some((_, gates)) => gates.clone(),
            None => gates(&record).to_vec(),
        };
        let tasks = self.goal.read(cx).tasks(cx).into_iter();
        let tasks = tasks.map(|task| (task.id, task.title.into(), false));
        let tasks = tasks.collect::<Vec<Choice>>();
        let target = self.target(&tasks);
        let rule = gates.iter().find(|gate| is_of(gate, &stage.id, &target));
        let rule = rule.cloned().unwrap_or_else(|| Gate {
            stage: stage.id.clone(),
            task_id: Some(target.clone()).filter(|task| !task.is_empty()),
            ..Gate::default()
        });
        let is_both = !target.is_empty() && gates.iter().any(|gate| is_of(gate, &stage.id, ""));
        let inherits = is_both.then(|| quiet(cx.text("projects.updates.inherit"), cx));
        let foot = self.draft.is_some().then(|| self.draw_foot(cx));
        column()
            .gap(px(12.))
            .child(
                quiet(cx.text("projects.updates.ruleHint"), cx)
                    .text_size(px(14.))
                    .line_height(px(20.)),
            )
            .child(self.draw_target(&table, &gates, &stage.id, &tasks, cx))
            .children(inherits)
            .child(self.draw_rule(&record, &table, &rule, cx))
            .children(self.error.clone().map(|words| wrong(words, cx)))
            .children(foot)
            .relative()
            .named("rules")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(stage: &str, task: Option<&str>, waits: bool) -> Gate {
        Gate {
            stage: stage.into(),
            task_id: task.map(str::to_owned),
            dependencies: Some(waits),
            ..Gate::default()
        }
    }

    #[test]
    fn a_stage_has_one_rule_for_all_and_one_for_each_task() {
        let all = [gate("ready", None, true), gate("ready", Some("a"), true)];
        let next = put(&all, gate("ready", Some("a"), false));
        assert_eq!(next.len(), 1);
        assert!(is_of(&next[0], "ready", ""));
        let next = put(&next, gate("active", None, true));
        assert_eq!(next.len(), 2);
        let named = Gate {
            owner: Some("p".into()),
            ..gate("ready", None, false)
        };
        assert_eq!(put(&next, named).len(), 2);
    }

    #[test]
    fn a_rule_that_asks_for_nothing_is_none() {
        assert!(is_empty(&gate("ready", None, false)));
        let mut one = gate("ready", None, false);
        one.required = Some(vec![]);
        assert!(is_empty(&one));
        one.required = Some(vec!["points".into()]);
        assert!(!is_empty(&one));
    }

    #[test]
    fn a_project_without_stages_of_its_own_begins_with_some() {
        let mut goal = Project::default();
        assert!(has_stages(&goal));
        let plan = goal.plan.get_or_insert_default();
        plan.work = Some(Table::default());
        assert!(!has_stages(&goal));
    }
}
