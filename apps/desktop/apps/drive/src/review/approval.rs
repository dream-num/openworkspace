//! One approval of a file: its steps, what the approvers were given, and what the person can decide.

use super::*;
use ows_ui::{
    Sides,
    formatted::formatted,
    parts::{Worded, glyph, small_button, small_input},
};

impl Review {
    pub(super) fn draw_approval(
        &self,
        known: &FileVersionsOutput,
        approval: &Approval,
        cx: &mut Context<Self>,
    ) -> Div {
        let paint = cx.paint();
        let (ground, ink) = match approval.status.as_str() {
            "approved" => (paint.success_container, paint.on_success_container),
            "declined" => (paint.error_container, paint.on_error_container),
            "pending" => (paint.warning_container, paint.on_warning_container),
            _ => (paint.surface_container_high, paint.on_surface),
        };
        let pending = approval.status == "pending";
        let asked_by = approval.requested_by_name.clone().unwrap_or_default();
        let category = approval
            .classification
            .as_ref()
            .and_then(|kind| kind.name.clone())
            .unwrap_or_else(|| cx.text("drive.approvals.unclassified").to_string());
        let mode = cx.text(&format!("drive.approvals.modeShort.{}", approval.mode));
        let mut lines: Vec<SharedString> = vec![cx.text_with(
            "drive.approvals.categoryLabel",
            &[("name", category.into())],
        )];
        if let (Some(due), true) = (approval.due_at, pending) {
            let date = cx.long(due as i64).to_string();
            lines.push(cx.text_with("drive.approvals.due", &[("date", date.into())]));
        }
        if approval.reset_count > 0 && pending {
            lines.push(cx.text_with(
                "drive.approvals.resetNotice",
                &[
                    ("count", approval.reset_count.into()),
                    ("version", approval.version_number.into()),
                ],
            ));
        }
        if approval.steps.len() > 1 {
            let done = approval
                .steps
                .iter()
                .filter(|step| step.decision == "approved")
                .count();
            lines.push(cx.text_with(
                "drive.approvals.stageCount",
                &[
                    ("done", done.into()),
                    ("total", approval.steps.len().into()),
                ],
            ));
        }
        let stamp = known
            .versions
            .iter()
            .flat_map(|version| &version.approvals)
            .find(|stamp| stamp.approval_id == approval.id)
            .map(|stamp| stamp_text(stamp, cx))
            .or_else(|| approval.approval_summary.clone().map(Into::into));
        let message = approval
            .message
            .clone()
            .filter(|message| !message.is_empty());
        card(cx)
            .p(px(12.))
            .gap(px(8.))
            .child(
                row()
                    .gap(px(8.))
                    .child(chip(
                        cx.text(&format!("drive.approvals.status.{}", approval.status)),
                        ground,
                        ink,
                    ))
                    .child(quiet(
                        format!("{} \u{b7} {mode}", tag(approval.version_number, cx)),
                        cx,
                    )),
            )
            .child(
                who::told(
                    "drive.approvals.requestedBy",
                    "who",
                    who::chip(
                        SharedString::from(format!("asker {}", approval.id)),
                        Card::person(&approval.requested_by, asked_by),
                        18.,
                        cx,
                    ),
                    vec![],
                    cx,
                )
                .relative()
                .named("requested-by"),
            )
            .children(lines.into_iter().map(|line| hint(line, cx)))
            .children(message.map(|message| {
                let name = format!("message {}", approval.id);
                formatted(&message, cx).relative().named(name)
            }))
            .children(self.draw_materials(known, approval, cx))
            .children(stamp.map(|text| draw_stamp(text, cx)))
            .children(
                approval
                    .steps
                    .iter()
                    .map(|step| draw_step(approval, step, cx)),
            )
            // Where it stands alone, the decision is in the foot of the place.
            .when(
                approval.can_decide == Some(true) && self.only.is_none(),
                |card| card.child(self.draw_decision(approval, cx)),
            )
            .when(pending && approval.can_cancel == Some(true), |card| {
                let id = approval.id.clone();
                card.child(
                    row().child(
                        small_button(SharedString::from(format!("cancel {id}")))
                            .ghost()
                            .worded(cx.text("drive.approvals.cancelRequest"))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.cancel(id.clone(), cx);
                            }))
                            .named("cancel-request"),
                    ),
                )
            })
    }

    /// The files and requests that were given with an approval. A file opens as it was submitted, beside the decision.
    pub(super) fn draw_materials(
        &self,
        known: &FileVersionsOutput,
        approval: &Approval,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let drive = self.drive.upgrade();
        let drive = drive.as_ref().map(|drive| drive.read(cx));
        // Until the list of files is there, nobody knows whether one of them is hidden from the person.
        let listed = drive.is_some_and(|drive| drive.files().is_some());
        let attached = submitted(known, approval).into_iter().skip(1);
        let attached = attached.map(|one| {
            let found = drive.and_then(|drive| drive.get(&one.file));
            let found = found.filter(|file| file.trashed_at.is_none());
            (found.map(|file| file.name.clone()), one)
        });
        let attached: Vec<_> = attached.collect();
        let files = attached.into_iter().map(|(name, one)| {
            if name.is_none() && listed {
                let hidden = quiet(cx.text("drive.approvals.hiddenFile"), cx);
                return row().relative().child(hidden).named("hidden-material");
            }
            let mut words = name.unwrap_or_else(|| cx.text("drive.file").to_string());
            if let Some(version) = one.version {
                words = format!("{words} \u{b7} {}", tag(version, cx));
            }
            let (file, approval) = (self.file.id.clone(), approval.id.clone());
            let id = SharedString::from(format!("material {}", one.file));
            let button = small_button(id.clone())
                .ghost()
                .icon(glyph("attach_file"))
                .worded(words)
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.only.is_some() {
                        return cx.emit(Reads(one.file.clone()));
                    }
                    let mut reading = Reading::approval(&file, &approval);
                    reading.at = one.file.clone();
                    open(reading.route(), window, cx);
                }));
            row().child(button.named(id.to_string()))
        });
        let files: Vec<_> = files.collect();
        let link = cx.text("drive.approvals.relatedRequest");
        let requests = detail(known, approval).map(|detail| texts_of(&detail["relatedRequestIds"]));
        let requests = requests.unwrap_or_default().into_iter().map(|id| {
            let route = Route::of(["approvals", &id]);
            row().child(
                small_button(SharedString::from(format!("material {id}")))
                    .ghost()
                    .icon(glyph("task_alt"))
                    .worded(link.clone())
                    .on_click(move |_, window, cx| open(route.clone(), window, cx)),
            )
        });
        let requests: Vec<_> = requests.collect();
        files
            .into_iter()
            .chain(requests)
            .map(IntoElement::into_any_element)
            .collect()
    }

    pub(super) fn draw_decision(&self, approval: &Approval, cx: &mut Context<Self>) -> Div {
        let button = |approved: bool, cx: &mut Context<Self>| {
            let (name, icon, text) = if approved {
                ("approve", "check", "drive.approvals.approve")
            } else {
                ("decline", "close", "drive.approvals.decline")
            };
            let approval = approval.clone();
            small_button(SharedString::from(format!("{name} {}", approval.id)))
                .icon(glyph(icon))
                .worded(cx.text(text))
                .disabled(self.busy)
                .map(|button| if approved { button.primary() } else { button })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.ask_to_decide(&approval, approved, window, cx);
                }))
                .named(name)
        };
        column()
            .gap(px(8.))
            .children(self.comments.get(&approval.id).map(|input| {
                div()
                    .relative()
                    .child(small_input(input, cx))
                    .named("approval-comment")
            }))
            .child(
                row()
                    .gap(px(8.))
                    .child(button(true, cx))
                    .child(button(false, cx)),
            )
    }
}

/// What was written down when an approval was asked for.
fn detail<'a>(known: &'a FileVersionsOutput, approval: &Approval) -> Option<&'a Value> {
    let asked = known.history.iter().find(|event| {
        event.event_kind == "requested" && event.approval_id.as_deref() == Some(&approval.id)
    });
    asked.and_then(|event| event.detail.as_ref())
}
/// The file of an approval and those attached to it, each in the version that was submitted: `approvalReferences` of
/// platform/core/src/drive-approvals.ts.
pub(super) fn submitted(known: &FileVersionsOutput, approval: &Approval) -> Vec<Submitted> {
    let mut all = vec![Submitted::new(
        &known.file_id,
        Some(approval.version_number),
    )];
    if let Some(detail) = detail(known, approval) {
        let attached = texts_of(&detail["attachmentIds"]).into_iter();
        all.extend(attached.map(|id| {
            let version = detail["attachmentVersions"][&id].as_i64();
            Submitted::new(id, version.filter(|version| *version > 0))
        }));
    }
    all
}

fn draw_step(approval: &Approval, step: &Step, cx: &App) -> Div {
    let label = match step.target_kind.as_str() {
        "manager" => cx.text("drive.approvals.target.manager"),
        "department_head" => cx.text("drive.approvals.target.departmentHead"),
        _ => step.target_label.clone().unwrap_or_default().into(),
    };
    let resolved = step.resolved_user_ids.iter();
    let people: Vec<Card> = match step.target_kind.as_str() {
        "external" => vec![],
        "user" if step.resolved_user_ids.is_empty() => {
            let one = step.target_id.iter().chain(&step.target_label);
            let one: Vec<_> = one.collect();
            let one = <[&String; 2]>::try_from(one).ok();
            one.map(|[id, name]| Card::person(id, name))
                .into_iter()
                .collect()
        }
        _ => resolved.filter_map(|id| named_in(approval, id)).collect(),
    };
    let chip = |place: &str, card: Card, size: f32| {
        let id = SharedString::from(format!("{place} {} {}", step.id, card.id));
        who::chip(id, card, size, cx)
    };
    let paint = cx.paint();
    let ink = match step.decision.as_str() {
        "approved" => paint.success,
        "declined" => paint.error,
        _ => paint.on_surface_variant,
    };
    let order = (approval.mode == "sequential").then(|| format!("{}.", step.step_order + 1));
    let by_several = step.require_all && step.resolved_user_ids.len() > 1;
    let votes = step.member_decisions.iter().flatten();
    // Who decides in whose place.
    let given = step.delegates.iter().flatten();
    let given = given.map(|one| (one.user_id.as_ref(), one.on_behalf_of_user_id.as_ref()));
    let voted = votes.clone();
    let voted = voted.map(|one| (one.user_id.as_ref(), one.on_behalf_of_user_id.as_ref()));
    let behalf: Vec<_> = given
        .chain(voted)
        .filter_map(|(one, other)| Some((named_in(approval, one?)?, named_in(approval, other?)?)))
        .collect();
    let approved = votes
        .clone()
        .filter(|vote| vote.decision.as_deref() == Some("approved"))
        .count();
    column()
        .gap(px(4.))
        .child(
            row()
                .gap(px(6.))
                .children(order.map(|order| quiet(order, cx)))
                .child(
                    row()
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .gap(px(6.))
                        .when(step.target_kind != "user" || people.is_empty(), |row| {
                            row.child(div().says(label))
                        })
                        .children(people.into_iter().map(|one| chip("asked", one, 18.))),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(ink)
                        .says(cx.text(&format!("drive.approvals.step.{}", step.decision))),
                ),
        )
        .children(behalf.into_iter().enumerate().map(|(at, (one, other))| {
            row()
                .flex_wrap()
                .gap_x(px(4.))
                .child(chip(&format!("for {at}"), one, 18.))
                .child(hint(cx.text("drive.approvals.onBehalf"), cx))
                .child(chip(&format!("behalf {at}"), other, 18.))
        }))
        .when(by_several, |part| {
            part.child(hint(
                cx.text_with(
                    "drive.approvals.groupProgress",
                    &[
                        ("approved", approved.into()),
                        ("total", step.resolved_user_ids.len().into()),
                    ],
                ),
                cx,
            ))
        })
        .children(votes.filter(|_| step.require_all).map(|vote| {
            let decision = vote.decision.as_deref().unwrap_or("pending");
            let mut text = cx.text(&format!("drive.approvals.step.{decision}"));
            if let Some(comment) = vote.comment.as_ref().filter(|text| !text.is_empty()) {
                text = format!("{text} \u{b7} {comment}").into();
            }
            let id = vote.user_id.clone().unwrap_or_default();
            let who = Card::person(id, vote.name.clone().unwrap_or_default());
            row()
                .flex_wrap()
                .gap_x(px(4.))
                .child(chip("vote", who, 16.))
                .child(hint(text, cx).min_w_0())
        }))
        .children(
            step.decided_by_name
                .clone()
                .filter(|_| !step.require_all && step.target_kind != "user")
                .map(|name| {
                    let who = Card::person(step.decided_by.clone().unwrap_or_default(), name);
                    let id = SharedString::from(format!("decided {}", step.id));
                    let text = "drive.approvals.decidedBy";
                    who::told(text, "who", who::chip(id, who, 16., cx), vec![], cx)
                        .text_size(px(12.))
                        .text_color(cx.paint().on_surface_variant)
                }),
        )
        .children(
            step.comment
                .clone()
                .filter(|comment| !step.require_all && !comment.is_empty())
                .map(|comment| hint(format!("\u{201c}{comment}\u{201d}"), cx)),
        )
}

/// Somebody an approval knows by id, with the name it has for them elsewhere.
fn named_in(approval: &Approval, id: &str) -> Option<Card> {
    let known = approval.steps.iter().flat_map(|step| {
        let asked = step.resolved_users.iter().flatten();
        let asked = asked.map(|one| (one.id.as_ref(), one.name.as_ref()));
        let voted = step.member_decisions.iter().flatten();
        let voted = voted.map(|one| (one.user_id.as_ref(), one.name.as_ref()));
        let decided = (step.decided_by.as_ref(), step.decided_by_name.as_ref());
        let target = (step.target_id.as_ref(), step.target_label.as_ref());
        let target = (step.target_kind == "user").then_some(target);
        asked.chain(voted).chain([decided]).chain(target)
    });
    let asker = &approval.requested_by_name;
    let mut known = known.chain([(Some(&approval.requested_by), asker.as_ref())]);
    let name = known.find_map(|(one, name)| name.filter(|_| one.is_some_and(|one| one == id)))?;
    Some(Card::person(id, name))
}

fn texts_of(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(|id| id.as_str().map(str::to_owned))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_file_is_read_in_the_version_that_was_submitted() {
        let known: FileVersionsOutput = serde_json::from_value(json!({
            "fileId": "plan", "fileName": "Plan", "fileKind": "doc", "currentVersion": 5,
            "lock": { "fileId": "plan", "locked": false }, "versions": [],
            "approvals": [{
                "id": "a1", "fileId": "plan", "versionId": "v3", "versionNumber": 3,
                "requestedBy": "ada", "mode": "parallel", "status": "pending", "resetCount": 0,
                "steps": [], "createdAt": 1, "updatedAt": 1
            }],
            "history": [
                { "id": "h0", "fileId": "plan", "approvalId": "a0", "eventKind": "requested",
                  "detail": { "attachmentIds": ["old"] }, "createdAt": 1 },
                { "id": "h1", "fileId": "plan", "approvalId": "a1", "eventKind": "requested",
                  "detail": { "attachmentIds": ["photo", "sheet"], "attachmentVersions": { "photo": 2 } },
                  "createdAt": 2 }
            ]
        }))
        .unwrap();
        let all = submitted(&known, &known.approvals[0]);
        let expected = [
            Submitted::new("plan", Some(3)),
            Submitted::new("photo", Some(2)),
            // An older request did not write it down, and the place says so.
            Submitted::new("sheet", None),
        ];
        assert_eq!(all, expected);
    }
}
