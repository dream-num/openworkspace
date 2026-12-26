//! The way a request will take, as the server works it out while the form is filled in, or for a template that is tried.

use crate::{
    chain::{behalf_of, someone},
    model::{Approver, Preview, PreviewStep},
    route::source_words,
};
use gpui::{App, Div, SharedString, div, prelude::*, px};
use ows_ui::{
    Named, Paints, Words,
    money::money,
    parts::{chip, column, quiet, row, symbol},
};

pub fn draw(preview: &Preview, cx: &App) -> Div {
    let sum = preview.amount.map(|sum| {
        let sum = money(sum, preview.currency.as_deref(), cx);
        quiet(
            cx.text_with(
                "approvals.preview.total",
                &[("amount", sum.as_ref().into())],
            ),
            cx,
        )
    });
    // What is wrong with a field stands under the field.
    let known = |message: &&String| {
        preview
            .field_errors
            .iter()
            .any(|error| error.message == **message)
    };
    let errors = preview.blocking_errors.iter();
    let errors = errors.filter(|message| !known(message));
    let incomplete = (!preview.field_errors.is_empty())
        .then(|| quiet(cx.text("approvals.preview.incomplete"), cx));
    column()
        .gap(px(12.))
        .children(sum)
        .children(incomplete)
        .children(errors.map(|message| draw_error(message, cx)))
        .children(draw_warnings(preview, cx))
        .child(draw_steps(preview, Seen::Request, cx))
        .children(draw_copies(preview, cx))
}
pub fn strong(words: impl Into<SharedString>) -> Div {
    div().font_weight(ows_ui::MEDIUM).child(words.into())
}
/// The way a sample takes through a template that is being made: with whose rules made it, and what the server notes
/// at each step. Beside the settings of one step the limits of its people are what counts.
pub fn draw_trial(
    preview: &Preview,
    step: Option<&str>,
    departments: &[(String, SharedString)],
    cx: &App,
) -> Div {
    let title = if preview.blocking_errors.is_empty() {
        "approvals.author.route"
    } else {
        "approvals.author.needs"
    };
    let rules = preview.applied_override_department_id.as_ref().map(|id| {
        let known = departments.iter().find(|(one, _)| one == id);
        let name = known.map_or_else(
            || cx.text("approvals.author.goneDepartment"),
            |(_, name)| name.clone(),
        );
        let words = cx.text_with(
            "approvals.author.overrideApplied",
            &[("name", name.as_ref().into())],
        );
        quiet(words, cx)
    });
    let passed = step.is_some_and(|step| {
        let reached = preview
            .steps
            .iter()
            .any(|one| one.base_step_spec_id == step);
        preview.blocking_errors.is_empty() && !reached
    });
    let errors = preview.blocking_errors.iter();
    column()
        .gap(px(12.))
        .child(strong(cx.text(title)))
        .children(rules)
        .children(errors.map(|message| draw_error(message, cx)))
        .children(draw_warnings(preview, cx))
        .children(passed.then(|| quiet(cx.text("approvals.limits.notReached"), cx)))
        .child(draw_steps(
            preview,
            if step.is_some() {
                Seen::Limits
            } else {
                Seen::Trial
            },
            cx,
        ))
        .children(draw_copies(preview, cx))
}

fn draw_error(message: &str, cx: &App) -> Div {
    let paint = cx.paint();
    row()
        .items_start()
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(8.))
        .bg(paint.error_container)
        .text_color(paint.on_error_container)
        .text_size(px(13.))
        .child(symbol("error").size(px(18.)))
        .child(div().flex_1().min_w_0().child(message.to_owned()))
}
fn draw_warnings<'a>(preview: &'a Preview, cx: &'a App) -> impl Iterator<Item = Div> + 'a {
    let warnings = preview.warnings.iter();
    warnings.map(|words| quiet(words.clone(), cx))
}
fn draw_copies(preview: &Preview, cx: &App) -> Option<Div> {
    if preview.copy_to.is_empty() {
        return None;
    }
    let people = preview
        .copy_to
        .iter()
        .map(|one| someone(&one.user_id, &one.name, None, cx));
    Some(
        column()
            .gap(px(6.))
            .child(quiet(cx.text("approvals.preview.copyToList"), cx))
            .child(row().flex_wrap().gap(px(6.)).children(people)),
    )
}

/// Where a way is shown, and with it what is said about its steps.
#[derive(Clone, Copy, PartialEq)]
enum Seen {
    Request,
    Trial,
    /// Beside the settings of a step by amount.
    Limits,
}
fn draw_steps(preview: &Preview, seen: Seen, cx: &App) -> Div {
    let count = preview.steps.len();
    let steps = preview.steps.iter().enumerate();
    column().children(steps.map(|(at, step)| draw_step(step, at + 1 == count, seen, cx)))
}

/// Which limit somebody decides by, where a step goes by amount.
fn limit_words(step: &PreviewStep, cx: &App) -> Option<SharedString> {
    let one = step
        .approvers
        .iter()
        .find(|one| one.limit_source.is_some())?;
    let limit = one.approval_limit.as_ref()?;
    let words = [
        one.role_name.clone().unwrap_or_default(),
        money(limit.amount, Some(&limit.currency), cx).to_string(),
        source_words(one.limit_source.as_deref()?, cx).to_string(),
    ];
    let words: Vec<_> = words.into_iter().filter(|word| !word.is_empty()).collect();
    Some(words.join(" \u{b7} ").into())
}

fn draw_step(step: &PreviewStep, last: bool, seen: Seen, cx: &App) -> Div {
    let paint = cx.paint();
    let covered = step
        .limit_covered
        .filter(|_| seen == Seen::Limits && step.skipped_reason.is_none() && !step.fallback);
    let mode = (step.approvers.len() > 1).then(|| {
        let word = if step.mode == "all" {
            "approvals.mode.all"
        } else {
            "approvals.mode.any_one"
        };
        chip(
            cx.text(word),
            paint.surface_container_high,
            paint.on_surface_variant,
        )
    });
    let people = step.approvers.iter().map(|one| match covered {
        Some(_) => {
            let behalf = one.delegated_from_name.as_ref();
            let behalf = behalf.map(|name| behalf_of(name, cx).to_string());
            someone(&one.user_id, &one.name, behalf, cx)
        }
        None => draw_approver(one, cx),
    });
    let limit = covered.and_then(|_| limit_words(step, cx));
    let notes = (seen != Seen::Request && limit.is_none())
        .then(|| step.notes.iter().map(|note| quiet(note.clone(), cx)));
    let limit = limit.map(|words| quiet(words, cx));
    let label = covered.map_or_else(
        || step.label.clone().into(),
        |covered| {
            cx.text(if covered {
                "approvals.limits.covered"
            } else {
                "approvals.limits.below"
            })
        },
    );
    let skipped = step.skipped_reason.clone().map(|why| quiet(why, cx));
    let passes = step
        .auto_pass_candidate
        .then(|| quiet(cx.text("approvals.preview.autoPassHint"), cx));
    let content = column()
        .flex_1()
        .min_w_0()
        .gap(px(6.))
        .pb(px(if last { 0. } else { 20. }))
        .child(
            row()
                .flex_wrap()
                .gap(px(8.))
                .min_h(px(24.))
                .child(strong(label).min_w_0().max_w_full())
                .children(mode),
        )
        .map(|card| match skipped {
            Some(why) => card.child(why),
            None => card.child(row().flex_wrap().gap(px(6.)).children(people)),
        })
        .children(passes)
        .children(limit)
        .children(notes.into_iter().flatten())
        .relative()
        .named(format!("preview {}", step.label));
    let number = row()
        .justify_center()
        .flex_none()
        .size(px(24.))
        .rounded_full()
        .bg(paint.primary_container)
        .text_color(paint.on_primary_container)
        .text_size(px(12.))
        .font_weight(ows_ui::MEDIUM)
        .child((step.step_order + 1).to_string());
    let line = (!last).then(|| div().w(px(1.)).flex_1().bg(paint.outline_variant));
    row()
        .items_start()
        .gap(px(12.))
        .child(
            column()
                .self_stretch()
                .items_center()
                .child(number)
                .children(line),
        )
        .child(content)
}

fn draw_approver(one: &Approver, cx: &App) -> Div {
    let limit = one
        .approval_limit
        .as_ref()
        .map(|limit| money(limit.amount, Some(&limit.currency), cx).to_string());
    let behalf = one
        .delegated_from_name
        .as_ref()
        .map(|name| behalf_of(name, cx).to_string());
    let own = (one.limit_source.as_deref() == Some("template"))
        .then(|| cx.text("approvals.limits.template").to_string());
    let role = one.role_name.clone();
    if limit.is_none() {
        let words: Vec<_> = role.into_iter().chain(behalf).collect();
        let words = (!words.is_empty()).then(|| words.join(" \u{b7} "));
        return someone(&one.user_id, &one.name, words, cx);
    }
    // A limit is what the step turns on, so it goes below the person where it has no room beside them.
    let words: Vec<_> = role.into_iter().chain(limit).chain(own).collect();
    row()
        .flex_wrap()
        .max_w_full()
        .gap_x(px(8.))
        .gap_y(px(4.))
        .child(someone(&one.user_id, &one.name, behalf, cx))
        .child(quiet(words.join(" \u{b7} "), cx).min_w_0().max_w_full())
}
