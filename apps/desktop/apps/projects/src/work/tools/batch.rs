//! Gives the chosen tasks one value.

use gpui::{App, Context, Entity, IntoElement, Render, Window, prelude::*, px};
use gpui_component::WindowExt;
use ows_ui::{
    Named,
    fields::problem,
    parts::{Ask, column, field},
    pick::choice_field,
};

use crate::work::{
    Work, label,
    model::{Put, is_computed},
    value::Value,
};

struct Batch {
    work: Entity<Work>,
    tasks: Vec<String>,
    key: String,
    value: Entity<Value>,
}
fn value_of(work: &Entity<Work>, key: &str, window: &mut Window, cx: &mut App) -> Entity<Value> {
    let model = work.read(cx).model.clone();
    let field = model.field(key).cloned();
    let options = model.options(key).map(<[_]>::to_vec);
    let name = label("value", cx);
    cx.new(|cx| Value::new("batch", name, field, options, vec![], window, cx))
}
impl Batch {
    fn choose(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        self.value = value_of(&self.work, &key, window, cx);
        self.key = key;
        cx.notify();
    }
}
impl Render for Batch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let work = self.work.read(cx);
        let own = work.model.fields.iter();
        let own = own.filter(|field| !is_computed(&field.kind));
        let own = own.map(|field| field.id.clone());
        let keys = ["stage", "priority", "parentTask"].map(str::to_owned);
        let keys = keys.into_iter().chain(own);
        let keys = keys.map(|key| (key.clone(), work.model.name(&key)));
        let this = cx.entity();
        let choice = choice_field("batch-field", &self.key, keys.collect(), {
            move |key, window, cx| this.update(cx, |this, cx| this.choose(key, window, cx))
        });
        let failed = work.problem(cx).map(|words| problem(words, cx));
        column()
            .gap(px(12.))
            .child(field(label("field", cx), choice, cx))
            .child(field(label("value", cx), self.value.clone(), cx))
            .children(failed)
            .named("batch")
    }
}
pub fn open(work: &Entity<Work>, tasks: Vec<String>, window: &mut Window, cx: &mut App) {
    work.update(cx, |work, cx| work.fail(None, cx));
    let group = work.read(cx).group();
    let key = match group {
        "" | "owner" | "state" => "stage".to_owned(),
        group => group.to_owned(),
    };
    let title = format!("{} \u{b7} {}", label("batch", cx), tasks.len());
    let value = value_of(work, &key, window, cx);
    let form = cx.new(|cx| {
        cx.observe(work, |_, _, cx| cx.notify()).detach();
        Batch {
            work: work.clone(),
            tasks,
            key,
            value,
        }
    });
    let (shown, asked) = (form.clone(), work.clone());
    Ask::new(title, label("apply", cx))
        .width(440.)
        .ready(move |cx| !asked.read(cx).is_busy(cx))
        .open(
            move |_, _| shown.clone().into_any_element(),
            move |window, cx| {
                let batch = form.read(cx);
                let values = batch.value.read(cx).read(cx);
                let (work, tasks, key) =
                    (batch.work.clone(), batch.tasks.clone(), batch.key.clone());
                work.update(cx, |work, cx| {
                    let then = |work: &mut Work, window: &mut Window, cx: &mut Context<Work>| {
                        work.select(vec![], cx);
                        window.defer(cx, |window, cx| window.close_dialog(cx));
                    };
                    work.change(tasks, &key, values, Put::Stay, None, window, cx, then);
                });
                false
            },
            window,
            cx,
        );
}
