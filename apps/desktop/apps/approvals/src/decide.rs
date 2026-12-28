//! Deciding what waits in the hub. Each kind of line is decided by the module it comes from, and names the step or the
//! version that was read, so that a decision never lands on something newer.

use crate::{hold::Asked, model::HubItem};
use gpui::{Context, Entity, SharedString, Window, prelude::*, px};
use ows_api::{Capability, Value, approvals::RequestDecide};
use ows_client::CallError;
use ows_ui::{
    Calls, Paints, Words,
    money::money,
    parts::{Ask, column},
};
use serde_json::json;

/// What decides a line: a capability and what it is given.
pub fn decision(item: &HubItem, approve: bool, note: &str) -> (&'static str, Value) {
    let decided = if approve { "approved" } else { "declined" };
    let (id, mut input, word) = match item.kind.as_str() {
        "template" => (
            RequestDecide::ID,
            json!({ "id": item.id, "decision": decided, "stepId": item.actionable_step_id }),
            "comment",
        ),
        "file" => (
            "drive.approval.decide",
            json!({ "id": item.subject_ref_id, "decision": decided, "stepId": item.actionable_step_id,
                "expectedVersion": item.file_version_number }),
            "comment",
        ),
        "flow" => (
            "automation.decision.answer",
            json!({ "id": item.subject_ref_id, "approved": approve }),
            "note",
        ),
        _ => (
            "workspace.request.decide",
            json!({ "id": item.ap3_request_id.as_ref().unwrap_or(&item.subject_ref_id),
                "decision": if approve { "approve" } else { "decline" } }),
            "reason",
        ),
    };
    if !note.is_empty() {
        input[word] = note.into();
    }
    if let Some(input) = input.as_object_mut() {
        input.retain(|_, value| !value.is_null());
    }
    (id, input)
}

/// Whether a refusal says that the request is not what was read: someone decided first, or it moved on.
pub fn moved_on(error: &CallError) -> bool {
    matches!(error, CallError::Refused(refused) if matches!(refused.code.as_str(), "conflict" | "forbidden"))
}

/// Whether it can be decided together with others: what it asks for is written on its line, and its step is known.
pub fn joins(item: &HubItem) -> bool {
    let known =
        item.kind == "template" || (item.kind == "file" && item.file_version_number.is_some());
    item.can_decide && item.actionable_step_id.is_some() && known
}

/// Asks before a line of the list is decided: what it is, whose, and what it is worth. It is decided as it was read, so
/// the version stands there too. `asked` holds the list as it is until the answer.
pub fn ask_line<V: 'static>(
    item: &HubItem,
    approve: bool,
    asked: Entity<Asked>,
    window: &mut Window,
    cx: &mut Context<V>,
    then: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) {
    let (question, action) = words(approve);
    let name = item.requester.name.as_str();
    let mut whose = cx
        .text_with("approvals.detail.requester", &[("name", name.into())])
        .to_string();
    if let Some(version) = item.file_version_number {
        let version = cx.text_with("approvals.fileVersion", &[("version", version.into())]);
        whose = format!("{whose} \u{b7} {version}");
    }
    let sum = item
        .amount
        .map(|sum| money(sum, item.currency.as_deref(), cx));
    let lines: Vec<_> = [Some(item.title.clone().into()), Some(whose.into()), sum]
        .into_iter()
        .flatten()
        .collect::<Vec<SharedString>>();
    let view = cx.entity();
    Ask::new(cx.text(question), cx.text(action))
        .width(440.)
        .careful()
        .open(
            move |_, cx| {
                let _held = &asked;
                let lines = lines.iter().cloned();
                column()
                    .gap(px(4.))
                    .text_color(cx.paint().on_surface_variant)
                    .children(lines)
                    .into_any_element()
            },
            move |window, cx| {
                view.update(cx, |view, cx| then(view, window, cx));
                true
            },
            window,
            cx,
        );
}
/// What is asked before a decision, and what the button says that takes it.
pub fn words(approve: bool) -> (&'static str, &'static str) {
    if approve {
        (
            "approvals.decision.approveTitle",
            "approvals.decision.confirmApprove",
        )
    } else {
        (
            "approvals.decision.declineTitle",
            "approvals.decision.confirmDecline",
        )
    }
}

/// Decides one line, and tells how it went.
pub fn send<V: 'static>(
    item: &HubItem,
    approve: bool,
    note: &str,
    window: &Window,
    cx: &mut Context<V>,
    then: impl FnOnce(&mut V, Result<(), CallError>, &mut Window, &mut Context<V>) + 'static,
) {
    let (id, input) = decision(item, approve, note);
    cx.work_in(
        window,
        move |api| api.call_value(id, &input).map(|_| ()),
        then,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_is_decided_where_it_comes_from() {
        let item = |kind: &str| HubItem {
            id: "hub".into(),
            kind: kind.into(),
            subject_ref_id: "subject".into(),
            actionable_step_id: Some("step".into()),
            can_decide: true,
            ..Default::default()
        };
        let (id, input) = decision(&item("template"), true, "");
        assert_eq!(id, RequestDecide::ID);
        assert_eq!(
            input,
            json!({ "id": "hub", "decision": "approved", "stepId": "step" })
        );
        let (id, input) = decision(&item("flow"), false, "Not now");
        assert_eq!(id, "automation.decision.answer");
        assert_eq!(
            input,
            json!({ "id": "subject", "approved": false, "note": "Not now" })
        );
        let (id, input) = decision(&item("access"), false, "");
        assert_eq!(id, "workspace.request.decide");
        assert_eq!(input, json!({ "id": "subject", "decision": "decline" }));
        assert!(joins(&item("template")));
        assert!(
            !joins(&item("file")),
            "a file without its version is read first"
        );
        assert!(!joins(&item("flow")));
    }
}
