//! What an answer has to keep, and what a quiz gives for it: the two panels at the foot of a question.

use super::{
    Builder,
    edit::{Rule, Spot},
};
use crate::{
    model::{Question, Quiz, Sort},
    soft::field,
};
use gpui::{App, Context, Div, SharedString, Window, div, prelude::*, px};
use gpui_component::Disableable;
use ows_ui::{
    Named, Paints, Words,
    parts::{column, row, switch},
};

fn panel(cx: &App) -> Div {
    let paint = cx.paint();
    column()
        .gap(px(10.))
        .px(px(14.))
        .py(px(12.))
        .rounded(px(8.))
        .border_1()
        .border_color(paint.divider_soft)
        .bg(paint.surface_container_low)
}
fn line() -> Div {
    row().flex_wrap().items_start().gap(px(10.))
}

impl Builder {
    pub(super) fn draw_rules(
        &mut self,
        question: &Question,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        type Wide = (f32, f32);
        let pattern: [(Rule, &str, &str, Wide); 2] = [
            (Rule::Pattern, "pattern", "valPattern", (160., 0.)),
            (Rule::Message, "message", "valPatternMessage", (180., 0.)),
        ];
        let is_text = matches!(question.sort, Sort::ShortAnswer | Sort::Paragraph);
        let mut fields: Vec<(Rule, &str, &str, Wide)> = match question.sort {
            Sort::ShortAnswer | Sort::Paragraph => vec![
                (Rule::MinLength, "min-length", "valMinLength", (110., 110.)),
                (Rule::MaxLength, "max-length", "valMaxLength", (110., 110.)),
            ],
            Sort::Number | Sort::Currency => vec![
                (Rule::Min, "min", "valMin", (120., 120.)),
                (Rule::Max, "max", "valMax", (120., 120.)),
            ],
            Sort::Checkboxes => vec![
                (
                    Rule::MinSelected,
                    "min-selected",
                    "valMinSelected",
                    (130., 130.),
                ),
                (
                    Rule::MaxSelected,
                    "max-selected",
                    "valMaxSelected",
                    (130., 130.),
                ),
            ],
            Sort::LineItems => vec![
                (Rule::MinRows, "min-rows", "valMinRows", (120., 120.)),
                (Rule::MaxRows, "max-rows", "valMaxRows", (120., 120.)),
            ],
            _ => vec![],
        };
        let before = fields.len();
        if is_text || matches!(question.sort, Sort::Email | Sort::Phone) {
            fields.extend(pattern);
        }
        let mut lines = vec![];
        for (at, (rule, name, label, wide)) in fields.into_iter().enumerate() {
            if is_text && at == before {
                lines.push(self.draw_format(question, cx));
            }
            let spot = Spot::Rule(question.id.clone(), rule);
            let label = format!("forms.builder.{label}");
            lines.push(self.line(spot, (name, &label), wide, window, cx));
        }
        panel(cx).child(line().children(lines))
    }
    fn draw_format(&self, question: &Question, cx: &mut Context<Self>) -> Div {
        let own = question
            .validation
            .as_ref()
            .and_then(|rules| rules.format.clone());
        let (view, of) = (cx.entity(), question.id.clone());
        let set = move |format: String, window: &mut Window, cx: &mut App| {
            let format = Some(format).filter(|format| !format.is_empty());
            view.update(cx, |this, cx| {
                this.change_question(&of, window, cx, |one| {
                    one.validation.get_or_insert_default().format = format;
                });
            });
        };
        let offered = [
            ("", "forms.builder.valFormatNone"),
            ("email", "forms.qtype.email"),
            ("url", "forms.builder.valFormatUrl"),
        ];
        let offered = offered.map(|(format, label)| (format.to_owned(), cx.text(label)));
        let part = ("format", question.id.as_str());
        let choice = self.choice(part, &own.unwrap_or_default(), offered.into(), set, cx);
        let label = cx.text("forms.builder.valFormat");
        field(label, choice, cx)
            .flex_1()
            .min_w(px(120.))
            .max_w(px(140.))
    }

    pub(super) fn draw_key(
        &mut self,
        question: &Question,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = || question.id.clone();
        let points = ("points", "forms.quiz.pointsLabel");
        let points = self.line(Spot::Points(id()), points, (110., 110.), window, cx);
        let key = ("key", "forms.quiz.answerKeyLabel");
        let key = self.line(Spot::Key(id()), key, (180., 0.), window, cx);
        let praise = ("praise", "forms.quiz.correctFeedback");
        let praise = self.line(Spot::Praise(id()), praise, (180., 0.), window, cx);
        let blame = ("blame", "forms.quiz.incorrectFeedback");
        let blame = self.line(Spot::Blame(id()), blame, (180., 0.), window, cx);
        let on = question
            .quiz
            .as_ref()
            .is_some_and(|quiz| quiz.manual_grading == Some(true));
        let of = id();
        let by_hand = switch(SharedString::from(format!("manual {of}")), cx)
            .label(cx.text("forms.quiz.manualGrading"))
            .checked(on)
            .disabled(!self.can_edit)
            .on_click(cx.listener(move |this, on: &bool, window, cx| {
                this.change_question(&of, window, cx, |question| {
                    let quiz = question.quiz.get_or_insert_with(Quiz::default);
                    quiz.manual_grading = Some(*on);
                });
            }));
        let by_hand = div()
            .relative()
            .pb(px(6.))
            .text_size(px(13.))
            .child(by_hand)
            .named(self.name("manual", &question.id));
        panel(cx)
            .child(line().items_end().child(points).child(key).child(by_hand))
            .child(line().child(praise).child(blame))
    }
}
