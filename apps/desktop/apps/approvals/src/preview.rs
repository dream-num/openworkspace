//! The way a request will take, as the server works it out while the form is filled in, or for a template that is tried.

use crate::{
    chain::{draw_assigned, someone, who_is},
    model::{Approver, Assigned, Preview, PreviewStep},
    route::source_words,
};
use gpui::{App, Div, FontWeight, SharedString, div, prelude::*, px};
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
    let errors = errors.filter(|message| !known(message)).map(|message| {
        row()
            .items_start()
            .gap(px(6.))
            .text_color(cx.paint().error)
            .child(symbol("error").size(px(16.)).mt(px(2.)).flex_none())
            .child(div().flex_1().min_w_0().child(message.clone()))
    });
    let incomplete = (!preview.field_errors.is_empty())
        .then(|| quiet(cx.text("approvals.preview.incomplete"), cx));
    column()
        .gap(px(12.))
        .children(sum)
        .children(incomplete)
        .children(errors)
        .children(draw_warnings(preview, cx))
        .child(draw_cards(preview, cx))
        .children(draw_copies(preview, cx))
}
/// The steps of a request that is written, one below the other.
fn draw_cards(preview: &Preview, cx: &App) -> Div {
    let paint = cx.paint();
    let cards = preview.steps.iter().enumerate().map(|(at, step)| {
        let mode = (step.approvers.len() > 1).then(|| {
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
        let people = step.approvers.iter().map(|one| draw_approver(one, cx));
        let title = format!("{}. {}", step.step_order + 1, step.label);
        let head = row()
            .flex_wrap()
            .justify_between()
            .gap(px(8.))
            .child(strong(title).min_w_0().max_w_full())
            .children(mode);
        let card = column()
            .relative()
            .gap(px(6.))
            .px(px(14.))
            .py(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .bg(paint.surface)
            .child(head)
            .map(|card| match step.skipped_reason.clone() {
                Some(why) => card.child(quiet(why, cx)),
                None => card.child(row().flex_wrap().gap(px(6.)).children(people)),
            })
            .children(
                step.auto_pass_candidate
                    .then(|| quiet(cx.text("approvals.preview.autoPassHint"), cx)),
            )
            .named(format!("preview {}", step.label));
        let line = (at > 0).then(|| {
            let line = div().ml(px(24.)).w(px(2.)).h(px(10.));
            line.bg(paint.outline_variant)
        });
        column().children(line).child(card)
    });
    column().children(cards)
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
    let paint = cx.paint();
    let size = px(if step.is_some() { 14. } else { 16. });
    let title = if preview.blocking_errors.is_empty() {
        "approvals.author.route"
    } else {
        "approvals.author.needs"
    };
    let title = div()
        .text_size(size)
        .font_weight(FontWeight::BOLD)
        .child(cx.text(title));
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
    let errors = preview.blocking_errors.iter().map(|words| {
        div()
            .py(px(8.))
            .text_size(px(14.))
            .text_color(paint.error)
            .child(words.clone())
    });
    let warnings = preview.warnings.iter().map(|words| said(words.clone(), cx));
    let steps = preview.steps.iter().enumerate();
    let steps = steps.map(|(at, one)| draw_step(one, at, step.is_some(), cx));
    let copies = (!preview.copy_to.is_empty()).then(|| {
        let people = preview.copy_to.iter();
        let title = div()
            .font_weight(FontWeight::BOLD)
            .child(cx.text("approvals.preview.copyToList"));
        row()
            .flex_wrap()
            .gap(px(10.))
            .child(title)
            .children(people.map(|one| who_is(&one.user_id, &one.name, 24., cx)))
    });
    column()
        .gap(px(if step.is_some() { 8. } else { 12. }))
        .child(title)
        .children(rules)
        .children(errors)
        .children(warnings)
        .children(passed.then(|| said(cx.text("approvals.limits.notReached"), cx)))
        .child(column().gap(px(8.)).children(steps))
        .children(copies)
}
/// What there is to know about it, on a ground of its own.
pub fn said(words: impl IntoElement, cx: &App) -> Div {
    let paint = cx.paint();
    div()
        .p(px(12.))
        .rounded(px(8.))
        .bg(paint.surface_tonal)
        .text_size(px(14.))
        .line_height(px(22.))
        .text_color(paint.on_surface_variant)
        .child(words)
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
/// One step of the way that is tried. `beside` the settings of a step by amount it says whether the limit is enough.
fn draw_step(step: &PreviewStep, at: usize, beside: bool, cx: &App) -> Div {
    let paint = cx.paint();
    let covered = step
        .limit_covered
        .filter(|_| beside && step.skipped_reason.is_none() && !step.fallback);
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
    let mode = covered.is_none().then(|| {
        let word = match (&step.skipped_reason, step.mode.as_str()) {
            (Some(_), _) => "approvals.stepStatus.skipped",
            (None, "all") => "approvals.mode.all",
            (None, _) => "approvals.mode.any_one",
        };
        quiet(cx.text(word), cx)
    });
    let count = cx.text_with("approvals.routing.count", &[("index", (at + 1).into())]);
    let head = row()
        .flex_wrap()
        .gap(px(8.))
        .child(chip(
            count,
            paint.secondary_container,
            paint.on_secondary_container,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(if beside { 14. } else { 16. }))
                .font_weight(FontWeight::BOLD)
                .child(label),
        )
        .children(mode);
    let small = |words: SharedString| quiet(words, cx).text_size(px(12.)).line_height(px(16.));
    let people = step.approvers.iter().map(|one| {
        let behalf = one.delegated_from_name.as_ref();
        let behalf = behalf.map(|name| small(format!("\u{2190} {name}").into()));
        row()
            .max_w_full()
            .child(who_is(&one.user_id, &one.name, 24., cx))
            .children(behalf)
    });
    let limit = covered.and_then(|_| limit_words(step, cx));
    let notes = limit.is_none().then(|| step.notes.iter().cloned());
    let notes = notes.into_iter().flatten().map(|note| small(note.into()));
    let passes = step
        .auto_pass_candidate
        .then(|| small(cx.text("approvals.preview.autoPassHint")));
    column()
        .relative()
        .gap(px(if beside { 4. } else { 8. }))
        .py(px(if beside { 10. } else { 12. }))
        .px(px(12.))
        .rounded(px(8.))
        .bg(if beside {
            paint.surface_tonal
        } else {
            paint.surface
        })
        .child(head)
        .children(step.skipped_reason.clone().map(|why| small(why.into())))
        .children(passes)
        .child(row().flex_wrap().gap(px(10.)).children(people))
        .children(limit.map(small))
        .children(notes)
        .named(format!("preview {}", step.label))
}

/// Who decides at a step: with their role, the limit they decide by, and for whom.
fn draw_approver(one: &Approver, cx: &App) -> Div {
    let limit = one
        .approval_limit
        .as_ref()
        .map(|limit| money(limit.amount, Some(&limit.currency), cx).to_string());
    let own = (one.limit_source.as_deref() == Some("template"))
        .then(|| cx.text("approvals.limits.template").to_string());
    if one.delegated_from_name.is_some() {
        let words = one.role_name.clone().into_iter().chain(limit).chain(own);
        let words = words.collect::<Vec<_>>().join(" \u{b7} ");
        let assigned = Assigned {
            user_id: one.user_id.clone(),
            name: one.name.clone(),
            role_name: (!words.is_empty()).then_some(words),
            on_behalf_of_user_id: one.delegated_from_user_id.clone(),
            on_behalf_of_name: one.delegated_from_name.clone(),
        };
        return draw_assigned(&assigned, cx);
    }
    let role = one.role_name.as_ref().map(|role| format!("({role})"));
    let words: Vec<_> = role.into_iter().chain(limit).chain(own).collect();
    let words = (!words.is_empty()).then(|| words.join(" \u{b7} "));
    someone(&one.user_id, &one.name, words, cx)
}
