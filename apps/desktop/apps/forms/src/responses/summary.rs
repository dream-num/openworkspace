//! The answers to each question together.

use super::{
    Responses,
    answer::{self, amount},
    charts::{bars, grid, pie},
    look::{badge, beside, card, title},
    value::{self, Shown, plain},
};
use crate::model::{Share, Sort, Stats};
use gpui::{
    AnyElement, App, Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, div, px,
};
use ows_ui::{
    Paints, Words,
    parts::{column, row},
    prose::Prose,
};
use serde_json::Value;
use std::rc::Rc;

impl Responses {
    pub(super) fn draw_stats(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(stats) = self.summary.ready().and_then(|all| all.questions.get(at)) else {
            return div().into_any_element();
        };
        let answered = [("count", plain(stats.answered_count).into())];
        let answered = cx.text_with("forms.responses.answeredCount", &answered);
        // A long title goes on under itself, and how many answered stays at the right of it.
        let head = row()
            .w_full()
            .items_start()
            .gap(px(10.))
            .child(title(stats.title.clone()).flex_1())
            .child(badge(None, answered, cx));
        card(self.small(), cx)
            .id(("question", at))
            .child(head)
            .children(self.draw_shares(at, stats, cx))
            .children(self.draw_grid(stats, cx))
            .children(numbers(stats, cx))
            .children(self.draw_latest(stats, cx))
            .into_any_element()
    }

    /// How the answers are shared out. People and departments have their names, and not the ids that were kept.
    fn draw_shares(&self, at: usize, stats: &Stats, cx: &mut Context<Self>) -> Option<Div> {
        let shares = stats.distribution.as_ref().filter(|all| !all.is_empty())?;
        let named: Vec<Share>;
        let shares = match stats.sort {
            Sort::Person | Sort::Department => {
                let name = |share: &Share| Share {
                    label: self.names.of(&share.label).to_string(),
                    ..share.clone()
                };
                named = shares.iter().map(name).collect();
                &named
            }
            _ => shares,
        };
        if !matches!(stats.sort, Sort::MultipleChoice | Sort::Dropdown) {
            return Some(bars(shares, self.accent(cx), self.small(), cx));
        }
        let over = self
            .over
            .filter(|(of, _)| *of == at)
            .map(|(_, value)| value);
        let view = cx.weak_entity();
        let tell = move |value: usize, inside: bool, cx: &mut App| {
            let _ = view.update(cx, |this, cx| {
                let here = Some((at, value));
                if inside && this.over != here {
                    this.over = here;
                } else if !inside && this.over == here {
                    this.over = None;
                } else {
                    return;
                }
                cx.notify();
            });
        };
        Some(pie(shares, over, Rc::new(tell), cx))
    }
    fn draw_grid(&self, stats: &Stats, cx: &App) -> Option<Div> {
        let of = stats.grid_distribution.as_ref()?;
        let question = self.form(cx).questions.iter();
        let question = question.into_iter().find(|one| one.id == stats.question_id);
        let counted = value::counted(question, of);
        (!counted.0.is_empty() && !counted.1.is_empty()).then(|| grid(counted, cx))
    }
    /// What was written last, and the files that were sent.
    fn draw_latest(&self, stats: &Stats, cx: &App) -> Option<Div> {
        let latest = stats.recent_text.as_ref().filter(|all| !all.is_empty())?;
        if stats.sort == Sort::FileUpload {
            let all = latest.iter();
            let all = all.flat_map(|text| value::files(&Value::from(text.as_str())));
            let all: Vec<_> = all.collect();
            return Some(answer::files(&all, self.accent(cx), cx));
        }
        let paint = cx.paint();
        let question = self.form(cx).questions.iter();
        let question = question.into_iter().find(|one| one.id == stats.question_id);
        let texts = latest.iter().enumerate().map(|(at, text)| {
            let shown = question.map(|one| value::shown(one, Some(&text.as_str().into())));
            let shown = shown.unwrap_or(Shown::Text(text.clone()));
            let text = answer::line(&shown, &self.names, cx).unwrap_or_else(|| text.clone().into());
            let id = SharedString::from(format!("latest {} {at}", stats.question_id));
            div()
                .w_full()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(paint.surface_container_low)
                .text_size(px(13.))
                .line_height(px(18.))
                .child(Prose::new(id, text))
        });
        Some(
            column()
                .w_full()
                .gap(px(6.))
                .children(texts.collect::<Vec<_>>()),
        )
    }
}

/// The least, the middle and the most of what are numbers.
fn numbers(stats: &Stats, cx: &App) -> Option<Div> {
    let numeric = stats.numeric.as_ref()?;
    let badges = [
        ("forms.responses.statMin", numeric.min),
        ("forms.responses.statAvg", numeric.average),
        ("forms.responses.statMax", numeric.max),
    ];
    let badges = badges.map(|(id, value)| {
        badge(
            None,
            cx.text_with(id, &[("value", amount(value).into())]),
            cx,
        )
    });
    Some(beside().children(badges))
}
