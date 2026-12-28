//! The panel of the choice a flow ends with: each path with what it is taken for and who approves then. Values that
//! meet it are at hand for a look at who that is today, which asks the server and submits nothing.

use super::{
    Editor,
    form::{folds, lead},
};
use crate::{
    flow::Plain,
    model::{
        ends::{Approval, End, ends},
        tree::Node,
    },
    words,
};
use gpui::{App, Context, Div, Pixels, SharedString, div, prelude::*, px};
use ows_api::approvals::RequestPreview;
use ows_ui::{
    Calls, Language, Named, Paints, Words,
    parts::{Worded, column, row, small_button, tonal},
    who::{self, Card},
};
use serde_json::{Value, json};
use std::rc::Rc;

/// What became of a look at who approves.
#[derive(Clone)]
pub(super) enum Looked {
    Asking,
    /// The route is no longer the one the path was made for.
    Changed,
    Failed,
    Now(Rc<Value>),
}

/// A line of the panel in what a browser gives letters of this size, which is more for Chinese.
fn line_height(cx: &App) -> Pixels {
    px(match cx.language() {
        Language::English => 16.,
        _ => 20.,
    })
}
fn quiet(text: impl Into<SharedString>, cx: &App) -> Div {
    lead(text, cx).line_height(line_height(cx))
}

/// The same values under another guard are looked at anew.
fn name_of(approval: &Approval, end: &End) -> String {
    format!("{} {}", approval.template, end.when.unwrap_or_default())
}

impl Editor {
    /// The form of the choice, or nothing where its paths are none that end the flow.
    pub(super) fn ends_form(&self, node: &Node, cx: &mut Context<Self>) -> Option<Div> {
        let ends = ends(&self.nodes, &node.pointer)?;
        let count = [("count", ends.len().into())];
        let count = quiet(cx.text_with("flows.condition.first", &count), cx);
        let previews = ends.iter().any(|end| end.approval.is_some());
        let effect = previews.then(|| quiet(cx.text("flows.paths.effect"), cx));
        let form = column()
            .w_full()
            .min_w_0()
            .pt(px(6.))
            .child(count)
            .children(effect.map(|effect| effect.mt(px(12.))));
        let paths = ends.iter().enumerate();
        let paths =
            paths.map(|(at, end)| self.end(at, end, cx).mt(px(if at == 0 { 12. } else { 0. })));
        Some(form.children(paths.collect::<Vec<_>>()))
    }

    fn end(&self, at: usize, end: &End, cx: &mut Context<Self>) -> Div {
        let paint = cx.paint();
        let (ground, ink) = match end.review {
            true => (paint.warning_container, paint.on_warning_container),
            false => (paint.primary_container, paint.on_primary_container),
        };
        let number = div()
            .flex_none()
            .px(px(8.))
            .py(px(2.))
            .rounded_full()
            .bg(ground)
            .text_color(ink)
            .text_size(px(12.))
            .line_height(px(16.))
            .font_weight(ows_ui::MEDIUM)
            .child((at + 1).to_string());
        let title = div()
            .min_w_0()
            .font_weight(ows_ui::MEDIUM)
            .child(words::end_title(end, cx));
        let whole = column()
            .w_full()
            .min_w_0()
            .py(px(16.))
            .border_t_1()
            .border_color(paint.outline_variant)
            .child(row().gap(px(8.)).child(number).child(title))
            .child(quiet(words::end_summary(end, cx), cx).mt(px(6.)));
        let example = end.approval.as_ref();
        let example = example.map(|approval| self.example(approval, end, cx));
        let guard = end.when.filter(|when| !when.is_empty());
        let guard = guard.map(|when| self.guard(end.name, when, cx));
        whole
            .children(example)
            .children(guard)
            .relative()
            .named(format!("end-form {}", end.name))
    }

    /// The condition as it is written, under a line that opens it.
    fn guard(&self, name: &str, when: &str, cx: &mut Context<Self>) -> Div {
        let name = format!("guard {name}");
        let open = self.manual.contains_key(&name);
        let label = cx.text("flows.paths.guard");
        let line = folds(name.clone(), label, open, 14., cx);
        let line = self.unfolding(line, &name, cx).named(name);
        let written = open.then(|| {
            div()
                .w_full()
                .min_w_0()
                .pt(px(4.))
                .font_family("Menlo")
                .text_size(px(13.))
                .line_height(px(16.))
                .child(when.to_owned())
        });
        column()
            .w_full()
            .min_w_0()
            // The line has room of its own above and below it.
            .mt(px(8.))
            .when(!open, |guard| guard.mb(px(-4.)))
            .child(row().child(line))
            .children(written)
    }

    fn example(&self, approval: &Approval, end: &End, cx: &mut Context<Self>) -> Div {
        let values = approval.values.iter().map(|(name, value)| {
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            format!("{name} = {value}")
        });
        let values = values.collect::<Vec<_>>().join(", ");
        let values = cx.text_with("flows.paths.example", &[("values", values.into())]);
        let name = name_of(approval, end);
        let looked = self.looked.get(&name);
        let id = SharedString::from(format!("preview {}", end.name));
        let look = tonal(small_button(id.clone()), cx)
            .h(px(32.))
            .px(px(18.))
            .worded(cx.text("flows.paths.preview"))
            .loading(matches!(looked, Some(Looked::Asking)));
        let asked = approval.clone();
        let look = look.on_click(cx.listener(move |this, _, _, cx| {
            this.look(name.clone(), asked.clone(), cx);
        }));
        let high = line_height(cx);
        let said = |id: &str| div().w_full().line_height(high).child(cx.text(id));
        let answer = match looked {
            None | Some(Looked::Asking) => None,
            Some(Looked::Changed) => Some(("changed", said("flows.paths.changed"))),
            Some(Looked::Failed) => Some(("failed", said("flows.paths.failed"))),
            Some(Looked::Now(route)) => Some(("now", approve(route, end.name, cx))),
        };
        let answer = answer.map(|(state, answer)| {
            let answer = answer.min_w_0().mt(px(12.)).relative();
            answer.named(format!("looked {} {state}", end.name))
        });
        column()
            .w_full()
            .min_w_0()
            .mt(px(12.))
            .child(quiet(values, cx))
            .child(row().mt(px(12.)).child(look.named(id)))
            .children(answer)
    }

    /// Asks who would approve the path's own values now.
    fn look(&mut self, name: String, approval: Approval, cx: &mut Context<Self>) {
        self.looked.insert(name.clone(), Looked::Asking);
        cx.notify();
        let input = json!({ "templateId": approval.template, "formValues": approval.values });
        cx.call::<Plain<RequestPreview>>(input, move |this, answer, cx| {
            // Another step was chosen meanwhile, and nobody waits for it.
            let Some(looked) = this.looked.get_mut(&name) else {
                return;
            };
            *looked = match answer {
                Ok(route) => match approval.matches(&route) {
                    Ok(true) => Looked::Now(Rc::new(route)),
                    Ok(false) => Looked::Changed,
                    Err(_) => Looked::Failed,
                },
                Err(_) => Looked::Failed,
            };
            cx.notify();
        });
    }
}

/// The stages of a route with whom each asks, to whom it is copied, and what the route itself warns of.
fn approve(route: &Value, path: &str, cx: &App) -> Div {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let people = |of: &str, people: &Value| {
        let chips = list(people).into_iter().enumerate().map(|(at, one)| {
            let text = |key: &str| one[key].as_str().unwrap_or_default().to_owned();
            let card = Card::person(text("userId"), text("name"));
            let id = SharedString::from(format!("{path} {of} {at}"));
            who::chip(id, card, 24., cx)
        });
        chips.collect::<Vec<_>>()
    };
    let line = || row().w_full().min_w_0().flex_wrap().gap(px(8.)).py(px(4.));
    let stages = list(&route["steps"]).into_iter().enumerate();
    let stages = stages.map(|(at, stage)| {
        let label = stage["label"].as_str().unwrap_or_default().to_owned();
        let label = div().w_full().font_weight(ows_ui::MEDIUM).child(label);
        line()
            .child(label)
            .children(people(&at.to_string(), &stage["approvers"]))
    });
    let copied = people("copied", &route["copyTo"]);
    let copied = (!copied.is_empty()).then(|| {
        let to = cx.text_with("flows.paths.copy", &[("names", "".into())]);
        line()
            .mt(px(12.))
            .child(to.trim().to_owned())
            .children(copied)
    });
    let warnings = list(&route["warnings"]);
    let warnings = warnings.iter().filter_map(Value::as_str);
    let warnings = warnings.map(|warning| quiet(warning.to_owned(), cx).mt(px(12.)));
    column()
        .w_full()
        .children(stages)
        .children(copied)
        .children(warnings.collect::<Vec<_>>())
}
