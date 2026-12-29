//! What a run could not finish and what helps, and whether a save that nobody confirmed arrived after all: the page's
//! `RecoveryNotice` in `modules/copilot/client/Conversation.tsx`. The workspace works it out and tells it with the run.

use crate::talk::Talk;
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement, Role, SharedString, Styled,
    div, prelude::*, px,
};
use gpui_component::Disableable;
use ows_api::{
    copilot::{RunRead, RunReadInput, run_read::Recovery},
    office::{ToolResult, ToolResultInput},
    workspace::{TaskGet, TaskGetInput},
};
use ows_client::Api;
use ows_ui::{
    Answer, Calls, Named, Paints, Sides, Words,
    parts::{button, column},
};

/// What the person can do about it, in words.
fn advice(issue: &Recovery, cx: &App) -> SharedString {
    if let Some(total) = &issue.circular_total {
        let given = [("row", total.row.into()), ("column", total.column.into())];
        return cx.text_with("copilot.recovery.circular", &given);
    }
    let fields = issue.fields.as_deref().unwrap_or_default();
    if !fields.is_empty() && issue.next_action == "correct_input" {
        let given = [("field", fields.join(", ").into())];
        return cx.text_with("copilot.recovery.fields", &given);
    }
    let own = format!("copilot.recovery.{}", issue.next_action);
    let own = cx.language().text_if(&own);
    own.unwrap_or_else(|| cx.text("copilot.recovery.inspect"))
}

/// Looks at the original task, or at the step as the run has it now. Another file is never taken for it, and nothing
/// is begun again while the result is unknown.
fn became(api: &Api, run: &str, issue: &Recovery) -> Answer<&'static str> {
    let Some(task) = issue.task.clone() else {
        let run = api.call::<RunRead>(&RunReadInput {
            id: run.to_owned(),
            ..Default::default()
        })?;
        let mut steps = run.run.steps.iter();
        let step = steps.find(|step| step.call == issue.call);
        let saved = step.is_some_and(|step| step.outcome == "done" && step.output_file.is_some());
        return Ok(if saved { "confirmed" } else { "unknown" });
    };
    let id = task.clone();
    let state = api.call::<TaskGet>(&TaskGetInput { id })?.state;
    Ok(match state.as_str() {
        "running" | "waiting" | "queued" => "pending",
        "done" => {
            api.call::<ToolResult>(&ToolResultInput { id: task })?;
            "confirmed"
        }
        _ => "unknown",
    })
}

impl Talk {
    /// What stands after what a run did, where something is left to do or was put right on the way.
    pub fn recovery(&self, at: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let turn = &self.rows[at].turn;
        let run = &turn.run;
        let ended = matches!(run.state.as_str(), "done" | "failed");
        if !ended
            || turn.scoped()
            || run.admin_review.is_some()
            || self.proposals.contains_key(&run.id)
        {
            return None;
        }
        let paint = cx.paint();
        let said = |words: SharedString| {
            div()
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(paint.on_surface_variant)
                .says(words)
        };
        let Some(issue) = &run.recovery else {
            let mut steps = turn.steps();
            let again = |step: &ows_api::copilot::run_read::Step| {
                step.outcome == "done" && (step.retried == Some(true) || step.corrects.is_some())
            };
            return steps.any(again).then(|| {
                said(cx.text("copilot.recovery.recovered"))
                    .id("recovered")
                    .role(Role::Status)
                    .relative()
                    .named("recovered")
                    .into_any_element()
            });
        };
        let step = turn.steps().find(|step| step.call == issue.call);
        // What the person decided themselves, or still decides, needs no advice.
        if step.is_some_and(|step| matches!(step.outcome.as_str(), "declined" | "proposed")) {
            return None;
        }
        let title = match turn.outputs().is_empty() {
            true => "copilot.recovery.stopped",
            false => "copilot.recovery.partialSave",
        };
        let state = self.checks.get(&run.id).copied();
        let check = (issue.next_action == "check_original_task").then(|| {
            button("check-original")
                .outline()
                .label(cx.text("copilot.recovery.check"))
                .disabled(state == Some(None))
                .on_click(cx.listener(move |this, _, _, cx| this.check(at, cx)))
                .named("check-original")
        });
        let state = state.flatten();
        let state = state.map(|state| div().says(cx.text(&format!("copilot.recovery.{state}"))));
        let notice = column()
            .id("recovery")
            .role(Role::Status)
            .relative()
            .items_to_start()
            .gap(px(6.))
            .px(px(12.))
            .py(px(4.))
            .border_s(px(3.))
            .border_color(paint.outline)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(paint.on_surface_variant)
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(paint.on_surface)
                    .says(cx.text(title)),
            )
            .child(div().child(advice(issue, cx)))
            .children(check.map(|check| div().mt(px(4.)).child(check)))
            .children(state)
            .named("recovery");
        Some(notice.into_any_element())
    }

    /// Asks what became of the save. Until that is known the button waits.
    fn check(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(run) = self.rows.get(at).map(|row| &row.turn.run) else {
            return;
        };
        let (id, Some(issue)) = (run.id.clone(), run.recovery.clone()) else {
            return;
        };
        self.checks.insert(id.clone(), None);
        self.grew(at, cx);
        let of = id.clone();
        cx.work(
            move |api| Ok(became(&api, &of, &issue).unwrap_or("unknown")),
            move |this, state: Answer<_>, cx| {
                // The task may be nobody's to see any more.
                let at = this.rows.iter().position(|row| row.turn.run.id == id);
                this.checks.insert(id, Some(state.unwrap_or("unknown")));
                if let Some(at) = at {
                    this.grew(at, cx);
                }
            },
        );
    }
}
