//! The way of a request: its steps, who is asked in each, what they decided, and what is still to come.

use crate::{
    inbox::{stages, state_chip, state_colors},
    model::{Assigned, Comment, Decision, Progress, Request, Step},
    tone::{dated, unfolds},
};
use gpui::{App, Div, FontWeight, SharedString, Window, div, prelude::*, px, relative};
use ows_ui::{
    Named, Paints, Sides, Words,
    parts::{chip, column, quiet, row},
    who::{Card, Known, chip as chip_of, told},
};
use std::{collections::BTreeSet, rc::Rc};

/// Shows the notes of a step, or puts them away.
pub type OnNotes = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// How far a request is, and a card for each step. `noted` are the steps whose notes are shown.
pub fn draw(request: &Request, noted: &BTreeSet<String>, on_notes: &OnNotes, cx: &App) -> Div {
    let last = request.steps.len().saturating_sub(1);
    let steps = request.steps.iter().enumerate().map(|(at, step)| {
        let shown = noted.contains(&step.id);
        draw_step(step, at == last, shown, on_notes.clone(), cx)
    });
    let progress = progress(request);
    column()
        .gap(px(12.))
        .children(progress.map(|progress| stages(&progress, false, cx)))
        .child(column().gap(px(10.)).children(steps))
}

/// Where a pending request stands. What came before it was last returned counts no more.
fn progress(request: &Request) -> Option<Progress> {
    let active = request.steps.iter().find(|step| step.status == "active")?;
    let returned = request
        .steps
        .iter()
        .filter(|step| step.status == "returned")
        .map(|step| step.step_order)
        .max();
    let now = request
        .steps
        .iter()
        .filter(|step| step.step_order > returned.unwrap_or(-1) && step.status != "skipped");
    let now: Vec<_> = now.collect();
    let current = now.iter().position(|step| step.id == active.id)?;
    Some(Progress {
        current: current as i64 + 1,
        total: now.len() as i64,
        approved: approved(active),
        required: if active.mode == "all" {
            active.assigned_users.len() as i64
        } else {
            1
        },
    })
}
fn approved(step: &Step) -> i64 {
    let approved = step.decisions.iter();
    approved.filter(|one| one.decision == "approved").count() as i64
}

fn draw_step(step: &Step, last: bool, noted: bool, on_notes: OnNotes, cx: &App) -> Div {
    let paint = cx.paint();
    let active = step.status == "active";
    let (ground, ink) = state_colors(&step.status, &paint);
    let state = chip(
        cx.text(&format!("approvals.stepStatus.{}", step.status)),
        ground,
        ink,
    );
    let several = step.assigned_users.len() > 1;
    let mode = several.then(|| {
        let word = if step.mode == "all" {
            "approvals.mode.all"
        } else {
            "approvals.mode.any_one"
        };
        chip(
            cx.text(word),
            paint.secondary_container,
            paint.on_secondary_container,
        )
    });
    let votes = (several && step.mode == "all").then(|| {
        let given = [
            ("approved", approved(step).into()),
            ("required", step.assigned_users.len().into()),
        ];
        quiet(cx.text_with("approvals.progress.votes", &given), cx)
    });
    let waits = |one: &&Assigned| {
        !step
            .decisions
            .iter()
            .any(|given| given.user_id == one.user_id)
    };
    let waiting = step.assigned_users.iter().filter(waits);
    let waiting: Vec<_> = waiting.map(|one| draw_assigned(one, cx)).collect();
    let asked = (mode.is_some() || !waiting.is_empty()).then(|| {
        row()
            .flex_wrap()
            .gap(px(6.))
            .children(mode)
            .children(votes)
            .children(waiting)
    });
    let due = step.due_at.filter(|_| active).map(|due| {
        let date = dated(due, cx);
        quiet(
            cx.text_with("approvals.detail.dueAt", &[("date", date.as_str().into())]),
            cx,
        )
    });
    let notes = (!step.notes.is_empty()).then(|| {
        let id = step.id.clone();
        let title = unfolds(
            SharedString::from(format!("notes {id}")),
            None,
            cx.text("approvals.progress.notes"),
            noted,
            paint.on_surface_variant,
            cx,
        )
        .text_size(px(13.))
        .on_click(move |_, window, cx| on_notes(&id, window, cx))
        .named(format!("notes {}", step.label));
        let words = noted.then(|| quiet(step.notes.join(" \u{b7} "), cx).ps(px(20.)));
        column().items_to_start().child(title).children(words)
    });
    // The line that leads on to the next step.
    let on = (!last).then(|| {
        div()
            .absolute()
            .top(relative(1.))
            .starts_at(px(24.))
            .w(px(2.))
            .h(px(11.))
            .bg(paint.outline_variant)
    });
    column()
        .relative()
        .gap(px(6.))
        .px(px(14.))
        .py(px(12.))
        .rounded(px(8.))
        .border_1()
        .map(|card| {
            if active {
                card.border_color(paint.primary).bg(paint.surface_tonal)
            } else {
                card.border_color(paint.outline_variant).bg(paint.surface)
            }
        })
        .child(
            row()
                .flex_wrap()
                .justify_between()
                .gap_x(px(8.))
                .gap_y(px(6.))
                .child(
                    div()
                        .min_w_0()
                        .max_w_full()
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{}. {}", step.step_order + 1, step.label)),
                )
                .child(state),
        )
        .children(asked)
        .children(due)
        .children(step.decisions.iter().map(|given| draw_decision(given, cx)))
        .children(notes)
        .children(on)
        .named(format!("step {}", step.label))
}

/// Someone on a line: their face, their name, and what they are here for.
pub fn someone(id: &str, name: &str, words: Option<String>, cx: &App) -> Div {
    let paint = cx.paint();
    pill()
        .rounded(px(12.))
        .bg(paint.secondary_container)
        .text_color(paint.on_secondary_container)
        // The name stays whole, and a long role goes on in the next line.
        .child(
            div()
                .min_w_0()
                .when(words.is_some(), |name| name.flex_none())
                .child(who_is(id, name, 20., cx)),
        )
        .children(words.map(|words| div().min_w_0().says(words)))
}
/// What the names of a step stand in.
fn pill() -> Div {
    row()
        .max_w_full()
        .ps(px(3.))
        .pe(px(10.))
        .py(px(2.))
        .text_size(px(12.))
        .line_height(px(18.))
        .font_weight(ows_ui::MEDIUM)
}
/// Somebody who is named, whose card opens at their name.
pub fn who_is(id: &str, name: &str, size: f32, cx: &App) -> Known {
    let card = Card::person(id, name.to_owned());
    chip_of(SharedString::from(format!("who {id}")), card, size, cx)
}

pub fn draw_assigned(one: &Assigned, cx: &App) -> Div {
    let role = one.role_name.as_ref().map(|role| format!("({role})"));
    let Some(behalf) = &one.on_behalf_of_name else {
        return someone(&one.user_id, &one.name, role, cx);
    };
    // Who decides for somebody else has a color of their own, and room for both names.
    let paint = cx.paint();
    pill()
        .flex_wrap()
        .gap_x(px(10.))
        .gap_y(px(4.))
        .rounded(px(12.))
        .bg(paint.tertiary_container)
        .text_color(paint.on_tertiary_container)
        .child(
            row()
                .min_w_0()
                .child(who_is(&one.user_id, &one.name, 20., cx))
                .children(role),
        )
        .child(draw_behalf(one.on_behalf_of_user_id.as_deref(), behalf, cx))
}
/// For whom somebody decides, with their face where the sentence has their name.
fn draw_behalf(id: Option<&str>, name: &str, cx: &App) -> Div {
    let who = match id {
        Some(id) => who_is(id, name, 18., cx).into_any_element(),
        None => name.to_owned().into_any_element(),
    };
    told("approvals.onBehalfOf", "name", who, vec![], cx)
}

fn draw_decision(given: &Decision, cx: &App) -> Div {
    let paint = cx.paint();
    let name = given
        .user_name
        .clone()
        .unwrap_or_else(|| given.user_id.clone());
    let agent = given.decided_by_agent.as_ref().map(|agent| {
        let words = cx.text_with(
            "approvals.detail.decidedByAgent",
            &[("name", (&agent.name).into())],
        );
        chip(words, paint.tertiary_container, paint.on_tertiary_container)
    });
    let behalf = given
        .on_behalf_of_name
        .as_ref()
        .map(|name| draw_behalf(given.on_behalf_of_user_id.as_deref(), name, cx));
    let who = row()
        .flex_wrap()
        .gap(px(6.))
        .font_weight(ows_ui::MEDIUM)
        .text_size(px(13.))
        .child(who_is(&given.user_id, &name, 20., cx))
        .children(behalf);
    column()
        .gap(px(4.))
        .py(px(2.))
        .child(
            row()
                .flex_wrap()
                .justify_between()
                .gap(px(4.))
                .text_color(paint.on_surface_variant)
                .child(who)
                .child(quiet(dated(given.decided_at, cx), cx).text_size(px(12.))),
        )
        .child(
            row()
                .flex_wrap()
                .gap(px(6.))
                .child(state_chip(&given.decision, cx))
                .children(agent),
        )
        .children(
            given
                .comment
                .as_ref()
                .map(|words| div().says(words.clone())),
        )
}

/// Whether a model wrote it: that begins with the workspace's mark for it.
fn of_a_model(words: &str) -> bool {
    let mark = words.trim_start().strip_prefix("[AI");
    mark.is_some_and(|rest| !rest.starts_with(|next: char| next.is_ascii_alphanumeric()))
}
pub fn draw_comment(comment: &Comment, cx: &App) -> Div {
    let paint = cx.paint();
    let system = comment.kind == "system" || comment.author_id.is_empty();
    let author = match system {
        true => comment.author_name.clone().into_any_element(),
        false => who_is(&comment.author_id, &comment.author_name, 20., cx).into_any_element(),
    };
    let badge = of_a_model(&comment.body).then(|| {
        chip(
            cx.text("approvals.aiDisclosure.badge"),
            paint.secondary_container,
            paint.on_secondary_container,
        )
    });
    column()
        .relative()
        .gap(px(4.))
        .px(px(12.))
        .py(px(10.))
        .rounded(px(8.))
        .bg(paint.surface_tonal)
        .child(
            row()
                .flex_wrap()
                .justify_between()
                .gap(px(6.))
                .text_color(paint.on_surface_variant)
                .child(
                    row()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::BOLD)
                        .child(author)
                        .children(badge),
                )
                .child(quiet(dated(comment.created_at, cx), cx).text_size(px(12.))),
        )
        .child(div().says(comment.body.clone()))
        .named(format!("comment {}", comment.body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_model_wrote_is_marked() {
        for words in [
            "[AI-generated] The sum fits.",
            " [AI \u{751f}\u{6210}] Fits.",
        ] {
            assert!(of_a_model(words), "{words}");
        }
        for words in ["[AIRPORT] taxi", "AI wrote this", ""] {
            assert!(!of_a_model(words), "{words}");
        }
    }

    fn step(id: &str, order: i64, status: &str) -> Step {
        Step {
            id: id.into(),
            step_order: order,
            status: status.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_returned_request_counts_from_its_new_start() {
        let mut request = Request {
            steps: vec![
                step("a", 0, "returned"),
                step("b", 1, "approved"),
                step("c", 2, "skipped"),
                step("d", 3, "active"),
                step("e", 4, "waiting"),
            ],
            ..Default::default()
        };
        request.steps[3].mode = "all".into();
        request.steps[3].assigned_users = vec![Assigned::default(), Assigned::default()];
        let progress = progress(&request).unwrap();
        assert_eq!((progress.current, progress.total), (2, 3));
        assert_eq!((progress.approved, progress.required), (0, 2));
    }
}
