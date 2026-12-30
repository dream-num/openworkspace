//! What each person answered: to one question after the other, or one person after the other.

use super::{
    Responses, answer,
    head::hinted,
    look::{apart, badge, beside, card, title},
    value,
};
use crate::{
    model::{Question, Response},
    soft::{choice, soft},
};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, SharedString, Styled, Window, div,
    px,
};
use gpui_component::{Disableable, button::Button};
use ows_ui::{
    Named, Paints, Sides, Words,
    cut::cut,
    parts::{Worded, glyph, small_button},
    prose::Prose,
};

/// Something that goes to a place in a row of things.
type Go = fn(&mut Responses, usize, &mut Context<Responses>);

impl Responses {
    /// The way to the one before and to the next, with where one stands between them.
    fn steps(
        &self,
        said: SharedString,
        at: usize,
        count: usize,
        go: Go,
        cx: &mut Context<Self>,
    ) -> Div {
        let step = |name: &'static str, id: &str, to: Option<usize>| -> Button {
            soft(small_button(name), cx)
                .worded(cx.text(id))
                .disabled(to.is_none())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(to) = to {
                        go(this, to, cx);
                    }
                }))
        };
        let before = step("before", "forms.responses.prev", at.checked_sub(1));
        let after = step(
            "after",
            "forms.responses.next",
            Some(at + 1).filter(|next| *next < count),
        );
        beside()
            .relative()
            .child(before.named("before"))
            .child(
                div()
                    .relative()
                    .text_size(px(13.))
                    .says(said)
                    .named("where"),
            )
            .child(after.named("after"))
    }
    fn draw_shown(&self, question: &Question, response: &Response, cx: &App) -> AnyElement {
        let shown = value::shown(question, response.answers.get(&question.id));
        let id = SharedString::from(format!("{} {}", response.id, question.id));
        let accent = self.accent(cx);
        answer::draw(id, &shown, &question.title, &self.names, accent, cx)
    }
    fn locked(&self, response: &Response, cx: &App) -> Option<Div> {
        let words = cx.text("forms.responses.recordLocked");
        let locked = response.record_locked;
        locked.then(|| badge(Some("lock"), words, cx))
    }

    pub(super) fn draw_chooser(&self, cx: &mut Context<Self>) -> AnyElement {
        let questions = &self.form(cx).questions;
        let count = questions.len();
        let at = self.question.min(count.saturating_sub(1));
        let all = questions.iter().enumerate();
        let all = all.map(|(at, one)| (at, format!("{}. {}", at + 1, one.title).into()));
        let all = all.collect();
        let view = cx.weak_entity();
        let choose = choice("question", &at, all, cx, move |at, _, cx| {
            let _ = view.update(cx, |this, cx| this.ask(at, cx));
        });
        let said = cx.text_with(
            "forms.responses.questionIndexOf",
            &[
                ("current", (at + 1).to_string().into()),
                ("total", count.to_string().into()),
            ],
        );
        card(self.small(), cx)
            .child(
                apart()
                    .w_full()
                    .child(div().flex_1().min_w(px(200.)).max_w(px(360.)).child(choose))
                    .child(self.steps(said, at, count, Self::ask, cx)),
            )
            .into_any_element()
    }
    pub(super) fn draw_answer(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let questions = &self.form(cx).questions;
        let question = questions.get(self.question.min(questions.len().saturating_sub(1)));
        let (Some(question), Some(response)) = (question, self.answers().get(at)) else {
            return div().into_any_element();
        };
        let who = format!("#{} \u{b7} {}", at + 1, self.who(response, cx));
        let who = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(12.))
            .text_color(cx.paint().on_surface_variant)
            .child(cut(who.clone()));
        let head = ows_ui::parts::row().w_full().gap(px(10.));
        card(self.small(), cx)
            .child(head.child(who).children(self.locked(response, cx)))
            .child(self.draw_shown(question, response, cx))
            .named(format!("answer {}", at + 1))
            .into_any_element()
    }

    pub(super) fn draw_walk(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(response) = self.current() else {
            return div().into_any_element();
        };
        let (at, count) = (self.at(), self.answers().len());
        let said = cx.text_with(
            "forms.responses.indexOf",
            &[
                ("current", (at + 1).to_string().into()),
                ("total", count.to_string().into()),
            ],
        );
        let locked = response.record_locked;
        let who = self.who(response, cx);
        let id = SharedString::from(format!("who {}", response.id));
        let who = div()
            .relative()
            .min_w_0()
            .line_height(px(20.))
            .text_color(cx.paint().on_surface_variant)
            .child(Prose::new(id, who))
            .named("who");
        let delete = self.held.read(cx).can_edit.then(|| {
            let ink = cx.paint().error;
            let waits = self.busy || locked;
            let button = soft(small_button("delete-response"), cx)
                .text_color(if waits { ink.opacity(0.46) } else { ink })
                .icon(glyph("delete"))
                .worded(cx.text("forms.action.delete"))
                .disabled(waits)
                .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx)));
            let hint = locked.then(|| cx.text("forms.responses.recordLockedDeleteHint"));
            hinted("delete-response", button, hint)
        });
        let steps = self.steps(said, at, count, Self::walk, cx);
        card(self.small(), cx)
            .child(
                apart()
                    .w_full()
                    .child(steps.children(self.locked(response, cx)))
                    .child(beside().child(who).children(delete)),
            )
            .into_any_element()
    }
    pub(super) fn draw_asked(
        &self,
        at: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let question = self.form(cx).questions.get(at);
        let (Some(question), Some(response)) = (question, self.current()) else {
            return div().into_any_element();
        };
        let grade = self.grades(cx) && value::graded(self.form(cx), question);
        let grade = grade.then(|| self.draw_grade(question, cx)).flatten();
        card(self.small(), cx)
            .child(title(question.title.clone()))
            .child(self.draw_shown(question, response, cx))
            .children(grade)
            .named(format!("asked {}", question.title))
            .into_any_element()
    }
}
