//! Who made a task, and what was changed of it since.

use gpui::{App, Context, Div, IntoElement, Render, Window, div, prelude::*, px};
use jiff::civil::DateTime;
use ows_api::{Capability, Value};
use ows_ui::{
    Calls, Loaded, Named, Sides, When, Words,
    parts::{Worded, bare, column, quiet, row, small_button, symbol, waiting_rows},
};
use serde_json::json;

use crate::{
    bits::{told, whose},
    fold::{act, part, wrong},
    sources::{Who, ms},
};

/// What the record writes between the start and the end.
const DASH: &str = " \u{2013} ";

/// One change of a task, as its record keeps it.
#[derive(Clone, Debug, Default)]
struct Change {
    who: String,
    name: String,
    at: i64,
    fields: Vec<String>,
    from: String,
    to: String,
}
fn change(value: &Value) -> Change {
    let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
    // The record keeps local times as machines write them.
    let when = |name: &str| {
        let said = text(name);
        let parts = said.split(DASH).map(|part| {
            part.parse::<DateTime>()
                .map(|at| at.strftime("%Y-%m-%d %H:%M").to_string())
                .unwrap_or_else(|_| part.to_owned())
        });
        parts.collect::<Vec<_>>().join(DASH)
    };
    let fields = value["fields"].as_array().into_iter().flatten();
    Change {
        who: text("by"),
        name: text("name"),
        at: ms(&text("at")).unwrap_or_default(),
        fields: fields
            .filter_map(|field| field.as_str().map(str::to_owned))
            .collect(),
        from: when("from"),
        to: when("to"),
    }
}
/// What a change is said to be: what weighs most of it.
fn words_of(fields: &[String]) -> &'static str {
    let has = |name: &str| fields.iter().any(|field| field == name);
    if has("created") {
        "projects.plan.added"
    } else if has("done") {
        "projects.plan.doneBy"
    } else if has("reopened") {
        "projects.plan.reopenedBy"
    } else if has("planned") {
        "projects.plan.scheduling"
    } else {
        "projects.plan.changed"
    }
}

/// A task as Tasks keeps it, with everything that was changed of it.
struct Whole;
impl Capability for Whole {
    const ID: &'static str = "todos.item.get";
    type Input = Value;
    type Output = Value;
}

pub struct History {
    task: String,
    creator: Option<Who>,
    is_open: bool,
    all: Loaded<Vec<Change>>,
    asked: bool,
}
impl History {
    pub fn new(task: &str, creator: Option<Who>) -> Self {
        Self {
            task: task.into(),
            creator,
            is_open: false,
            all: Loaded::Waiting,
            asked: false,
        }
    }
    fn turn(&mut self, cx: &mut Context<Self>) {
        self.is_open = !self.is_open;
        if self.is_open && !self.asked {
            self.read(cx);
        }
        cx.notify();
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        self.asked = true;
        self.all = Loaded::Waiting;
        cx.call::<Whole>(json!({ "item": self.task }), |this, answer, _| {
            this.asked = answer.is_ok();
            this.all.take(answer.map(|task| {
                let all = task["scheduleChanges"].as_array().into_iter().flatten();
                all.map(change).rev().collect()
            }));
        });
        cx.notify();
    }
    fn draw_change(at: usize, one: &Change, cx: &App) -> impl IntoElement + use<> {
        let name = Some(&one.name).filter(|name| !name.is_empty());
        let who = (one.who.as_str(), name.unwrap_or(&one.who).as_str());
        let who = whose(("changed", at), who, None, 20., cx);
        let edges = [
            (!one.from.is_empty()).then(|| one.from.clone()),
            (!one.to.is_empty()).then(|| format!("\u{2192} {}", one.to)),
        ];
        let edges = edges.into_iter().flatten().map(|edge| quiet(edge, cx));
        column()
            .gap(px(2.))
            .child(
                row()
                    .justify_between()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .child(told(who, words_of(&one.fields), &[], cx))
                    .child(quiet(cx.long(one.at), cx).flex_none()),
            )
            .child(column().ps(px(26.)).children(edges))
    }
    fn draw_all(&self, cx: &mut Context<Self>) -> Div {
        match &self.all {
            Loaded::Waiting => waiting_rows(2),
            Loaded::Failed(error) => row().gap(px(8.)).child(wrong(cx.problem(error), cx)).child(
                act("history-again", cx.text("ui.retry"), cx)
                    .on_click(cx.listener(|this, _, _, cx| this.read(cx))),
            ),
            Loaded::Ready(all) if all.is_empty() => {
                column().child(quiet(cx.text("projects.history.empty"), cx))
            }
            Loaded::Ready(all) => {
                let lines = all.iter().enumerate();
                let lines = lines.map(|(at, one)| Self::draw_change(at, one, cx));
                column().gap(px(10.)).children(lines.collect::<Vec<_>>())
            }
        }
    }
}
impl Render for History {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let creator = self.creator.as_ref().map(|who| {
            let shown = whose("creator", (&who.id, &who.name), None, 20., cx);
            told(shown, "projects.plan.author", &[], cx).text_size(px(13.))
        });
        let sign = if self.is_open {
            "keyboard_arrow_up"
        } else {
            "keyboard_arrow_down"
        };
        let turn = bare(small_button("task-history"), cx)
            .worded(cx.text("projects.plan.history"))
            .child(symbol(sign).size(px(16.)))
            .on_click(cx.listener(|this, _, _, cx| this.turn(cx)))
            .named("task-history");
        let body = self.is_open.then(|| self.draw_all(cx));
        part(cx)
            .child(
                row()
                    .justify_between()
                    .gap(px(8.))
                    .child(div().min_w_0().children(creator))
                    .child(turn),
            )
            .children(body.map(|body| div().relative().child(body).named("task-changes")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_says_what_weighs_most() {
        let fields = |names: &[&str]| {
            let names = names.iter().map(|name| (*name).to_owned());
            names.collect::<Vec<_>>()
        };
        assert_eq!(
            words_of(&fields(&["planned", "done"])),
            "projects.plan.doneBy"
        );
        assert_eq!(words_of(&fields(&["title"])), "projects.plan.changed");
        let one = change(&json!({
            "by": "ada", "at": "2026-03-02T09:00:00Z", "fields": ["planned"],
            "from": "2026-03-02T09:00:00 \u{2013} 2026-03-02T10:00:00",
        }));
        assert_eq!(one.from, "2026-03-02 09:00 \u{2013} 2026-03-02 10:00");
    }
}
