//! A task somebody proposes: what it comes from, and what is still to be said of it before it is one.

use gpui::{
    App, AppContext, Context, Entity, IntoElement, Render, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_component::{
    Disableable,
    button::ButtonVariants,
    date_picker::DatePickerState,
    input::{InputEvent, InputState},
};
use ows_api::Value;
use ows_client::Api;
use ows_ui::{
    Calls, Named, Route, Sides, Words,
    parts::{button, column, row},
    pick::{Day, choice_line, date_field},
};
use serde_json::json;

use super::first_of;
use crate::{
    fold::{act, way, wrong},
    form::written,
    goal::Goal,
    work::{label, model::people},
};

/// How long the title of such a task may be.
const LONGEST: usize = 200;

/// What a task is proposed from.
#[derive(Clone, Debug, Default)]
pub struct Idea {
    pub title: String,
    pub quote: String,
    /// Where it was said.
    pub to: Option<Route>,
    pub source: Option<Value>,
}
/// Whether two places are the same one.
fn is_same(a: &Value, b: &Value) -> bool {
    let parts = [
        "/type",
        "/id",
        "/anchor/kind",
        "/anchor/id",
        "/anchor/at",
        "/anchor/thread",
    ];
    let said = |of: &Value, part: &str| of.pointer(part).filter(|one| !one.is_null()).cloned();
    parts.iter().all(|part| said(a, part) == said(b, part))
}

pub struct Proposal {
    goal: Entity<Goal>,
    idea: Idea,
    title: Entity<InputState>,
    due: Entity<DatePickerState>,
    owner: String,
    /// Another task is wanted from the same place.
    split: bool,
    made: Option<String>,
    busy: bool,
    error: Option<SharedString>,
    _heard: [Subscription; 2],
}
impl Proposal {
    pub fn new(
        goal: Entity<Goal>,
        idea: Idea,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let first = first_of(&idea.title, LONGEST);
        let title = cx.new(|cx| InputState::new(window, cx).default_value(first));
        let heard = [
            cx.observe(&goal, |_, _, cx| cx.notify()),
            cx.subscribe(&title, |_, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            goal,
            idea,
            title,
            due: date_field(None, window, cx),
            owner: String::new(),
            split: false,
            made: None,
            busy: false,
            error: None,
            _heard: heard,
        }
    }
    /// The task that was made from the same place before.
    fn known(&self, cx: &App) -> Option<String> {
        let source = self.idea.source.as_ref().filter(|_| !self.split)?;
        let record = self.goal.read(cx).ready()?;
        let mut tasks = record.bindings.iter();
        let task = tasks.find(|one| {
            let task = one.task_schedule.as_ref();
            let task = task.filter(|task| task.state != "dismissed");
            let from = task.and_then(|task| serde_json::to_value(&task.source).ok());
            from.is_some_and(|from| !from.is_null() && is_same(&from, source))
        });
        task.map(|one| one.resource.id.clone())
    }
    fn make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.goal.read(cx).ready();
        let list = list.and_then(|record| record.schedule_id.clone());
        let title = self.title.read(cx).value();
        let title = first_of(title.trim(), LONGEST);
        let Some(list) = list.filter(|_| !title.is_empty() && !self.busy) else {
            return;
        };
        let mut input = json!({ "title": title, "list": list, "busy": false });
        if !self.owner.is_empty() {
            input["projectAssignee"] = self.owner.clone().into();
        }
        if let Some(due) = self.due.read(cx).date().start() {
            input["due"] = due.to_string().into();
        }
        if let Some(source) = &self.idea.source {
            input["source"] = source.clone();
            input["oncePerSource"] = (!self.split).into();
        }
        (self.busy, self.error) = (true, None);
        cx.notify();
        let make = move |api: Api| api.call_value("todos.item.create", &input);
        cx.work_in(window, make, |this, answer, _, cx| {
            this.busy = false;
            match answer {
                Ok(made) => this.made = made["id"].as_str().map(str::to_owned),
                Err(error) => this.error = Some(cx.problem(&error)),
            }
            this.goal.update(cx, |goal, cx| goal.saved(cx));
            cx.notify();
        });
    }
}
impl Render for Proposal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let said = SharedString::from(self.idea.quote.clone());
        let from = match self.idea.to.clone() {
            Some(to) => way("idea-source", said, to, cx),
            None => div().says(said).into_any_element(),
        };
        let open = |id: &str, cx: &App| {
            let to = Route::of(["tasks", "item", id]);
            way("idea-open", cx.text("projects.plan.taskOpen"), to, cx)
        };
        let body = column()
            .relative()
            .gap(px(10.))
            .child(row().child(from))
            .children(self.error.clone().map(|words| wrong(words, cx)));
        if let Some(made) = &self.made {
            return body.child(row().child(open(made, cx))).named("idea");
        }
        let record = self.goal.read(cx).ready();
        let is_listed = record
            .as_ref()
            .is_some_and(|record| record.schedule_id.is_some());
        let title = label("owner", cx);
        let none = (String::new(), title.clone(), false);
        let all = record.map(|record| people(&record)).unwrap_or_default();
        let all = all.into_iter().map(|(id, name)| (id, name.into(), false));
        let this = cx.entity();
        let choose = move |owner: String, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.owner = owner;
                cx.notify();
            });
        };
        let choices = std::iter::once(none).chain(all).collect();
        let owner = choice_line("idea-owner", title, &self.owner, choices, self.busy, choose);
        let due = div()
            .relative()
            .w(px(200.))
            .child(
                Day::new(&self.due)
                    .cleanable(true)
                    .disabled(self.busy)
                    .placeholder(label("due", cx)),
            )
            .named("idea-due");
        let end = match self.known(cx) {
            Some(known) => {
                let split = act("idea-split", cx.text("projects.pulse.split"), cx).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.split = true;
                        cx.notify();
                    }),
                );
                row()
                    .gap(px(12.))
                    .child(open(&known, cx))
                    .child(split.named("idea-split"))
            }
            None => {
                let is_named = !self.title.read(cx).value().trim().is_empty();
                let add = button("idea-add")
                    .primary()
                    .label(label("addTask", cx))
                    .disabled(self.busy || !is_named || !is_listed)
                    .on_click(cx.listener(|this, _, window, cx| this.make(window, cx)));
                row().child(add.named("idea-add"))
            }
        };
        body.child(written(&self.title, "idea-title", self.busy, cx))
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(div().w(px(220.)).child(owner))
                    .child(due),
            )
            .child(end)
            .named("idea")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::PROJECT;

    #[test]
    fn a_place_is_the_same_by_all_that_names_it() {
        let update = |id: &str| json!({ "type": PROJECT, "id": "p", "anchor": { "kind": "update", "id": id } });
        assert!(is_same(&update("a"), &update("a")));
        assert!(!is_same(&update("a"), &update("b")));
        assert!(!is_same(
            &update("a"),
            &json!({ "type": PROJECT, "id": "p" })
        ));
        // What is not said and what is said to be nothing are one.
        let bare = json!({ "type": "forms.response", "id": "r" });
        let none = json!({ "type": "forms.response", "id": "r", "anchor": null });
        assert!(is_same(&bare, &none));
    }
}
