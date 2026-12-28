//! What is asked before a request goes on: whether it is meant, what has to change, who else is to decide.

use super::{RequestView, sum_of};
use crate::{
    decide,
    hold::Holds,
    model::{ApproverAdd, RequestDecide, RequestReturn, RequestWithdraw},
    tone::dated,
};
use gpui::{
    App, Context, Entity, Focusable, FontWeight, IntoElement, Render, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::input::{InputState, TextareaState};
use ows_api::approvals::{self as api, RequestRemind};
use ows_ui::{
    Calls, Named, Paints, Words,
    parts::{Ask, area, column, confirm, field, input, row, toast, toast_problem},
    pick::{People, choice_field},
};

impl RequestView {
    /// Asks whether the decision is meant, and for a word to go with it. What was written stays when nobody agrees.
    pub(super) fn ask_decision(
        &mut self,
        approve: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(request), Some(step)) = (self.request.ready(), self.step()) else {
            return;
        };
        let title = SharedString::from(&request.title);
        let sum = sum_of(request, cx).map(|sum| format!(" \u{b7} {sum}"));
        let again = (request.resubmission_count > 0).then(|| {
            cx.text_with(
                "approvals.detail.resubmittedCount",
                &[("count", request.resubmission_count.into())],
            )
        });
        let name = request.requester_name.as_str();
        let whose = cx.text_with("approvals.detail.requester", &[("name", name.into())]);
        let whose = format!("{whose} \u{b7} {}", dated(request.created_at, cx));
        let last = (!approve && request.can_return).then(|| cx.text("approvals.decision.final"));
        let lines: Vec<_> = [again, Some(whose.into()), last]
            .into_iter()
            .flatten()
            .collect();
        let hint = cx.text("approvals.detail.decisionCommentPlaceholder");
        let begun = self.note.clone();
        let note = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 8)
                .placeholder(hint)
                .default_value(begun)
        });
        note.update(cx, |note, cx| note.focus(window, cx));
        cx.observe(&note, |this, note, cx| {
            this.note = note.read(cx).value().to_string();
        })
        .detach();
        let (question, action) = decide::words(approve);
        // It is decided at the step it is read at now, which stays on the screen until then.
        let asked = self.asks(cx);
        let (shown, view) = (note.clone(), cx.entity());
        Ask::new(cx.text(question), cx.text(action)).careful().open(
            move |_, cx| {
                let _held = &asked;
                let first = row()
                    .flex_wrap()
                    .child(div().font_weight(FontWeight::BOLD).child(title.clone()))
                    .children(sum.clone());
                let written = div()
                    .relative()
                    .child(area(&shown, cx))
                    .named("decision-note");
                column()
                    .gap(px(10.))
                    .text_color(cx.paint().on_surface_variant)
                    .child(first)
                    .children(lines.clone())
                    .child(field(
                        cx.text("approvals.detail.decisionComment"),
                        written,
                        cx,
                    ))
                    .into_any_element()
            },
            move |window, cx| {
                let note = note.read(cx).value().trim().to_owned();
                view.update(cx, |this, cx| {
                    this.decide(approve, step.clone(), note, window, cx)
                });
                true
            },
            window,
            cx,
        );
    }
    fn decide(
        &mut self,
        approve: bool,
        step: String,
        note: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        cx.notify();
        let input = api::RequestDecideInput {
            id: self.id.clone(),
            decision: if approve { "approved" } else { "declined" }.into(),
            comment: Some(note).filter(|note| !note.is_empty()),
            step_id: Some(step),
        };
        cx.call_in::<RequestDecide>(window, input, move |this, answer, window, cx| {
            let done = if approve {
                "approvals.notice.approved"
            } else {
                "approvals.notice.declined"
            };
            this.took(answer, done, true, window, cx);
        });
    }

    /// Shows the field for what has to change, or puts it away.
    pub(super) fn turn_return(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.more = false;
        self.back = match self.back {
            Some(_) => None,
            None => {
                let hint = cx.text("approvals.detail.returnPlaceholder");
                let words = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .auto_grow(3, 8)
                        .placeholder(hint)
                });
                words.update(cx, |words, cx| words.focus(window, cx));
                cx.observe(&words, |_, _, cx| cx.notify()).detach();
                Some(words)
            }
        };
        cx.notify();
    }
    pub(super) fn send_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(words), Some(step)) = (&self.back, self.step()) else {
            return;
        };
        let input = api::RequestReturnInput {
            id: self.id.clone(),
            comment: words.read(cx).value().trim().to_owned(),
            step_id: Some(step),
        };
        self.busy = true;
        cx.notify();
        cx.call_in::<RequestReturn>(window, input, |this, answer, window, cx| {
            this.took(answer, "approvals.notice.returned", true, window, cx);
        });
    }

    /// Shows the fields for another approver, or puts them away.
    pub(super) fn turn_approver(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.approver = match self.approver {
            Some(_) => None,
            None => {
                let steps = self.request.ready().map(|request| &request.steps);
                let limited = steps
                    .into_iter()
                    .flatten()
                    .any(|step| step.status == "active" && step.requires_authority);
                let approver = cx.new(|cx| Approver::new(limited, window, cx));
                cx.observe(&approver, |_, _, cx| cx.notify()).detach();
                Some(approver)
            }
        };
        cx.notify();
    }
    pub(super) fn add_approver(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asked) = self.approver.as_ref().map(|asked| asked.read(cx)) else {
            return;
        };
        let Some(user) = asked.chosen(cx) else {
            return;
        };
        let place = if asked.beside {
            "current_step"
        } else {
            "after_current"
        };
        let input = api::ApproverAddInput {
            id: self.id.clone(),
            user_id: user,
            position: Some(place.into()),
            label: Some(asked.label.read(cx).value().trim().to_owned())
                .filter(|label| !label.is_empty()),
            ..Default::default()
        };
        self.busy = true;
        cx.notify();
        cx.call_in::<ApproverAdd>(window, input, |this, answer, window, cx| {
            this.took(answer, "approvals.notice.approverAdded", false, window, cx);
        });
    }

    pub(super) fn ask_withdraw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        confirm(
            cx.text("approvals.withdraw.title"),
            cx.text("approvals.withdraw.lead"),
            cx.text("approvals.action.withdraw"),
            true,
            move |window, cx| {
                view.update(cx, |this, cx| {
                    this.busy = true;
                    let input = api::RequestWithdrawInput {
                        id: this.id.clone(),
                        reason: None,
                    };
                    cx.call_in::<RequestWithdraw>(window, input, |this, answer, window, cx| {
                        this.took(answer, "approvals.notice.withdrawn", false, window, cx);
                    });
                });
            },
            window,
            cx,
        );
    }

    /// Reminds those who are asked now, after saying who that is.
    pub(super) fn ask_remind(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(request) = self.request.ready() else {
            return;
        };
        let active = request.steps.iter().find(|step| step.status == "active");
        let names = active.into_iter().flat_map(|step| {
            let waits = |user: &&crate::model::Assigned| {
                !step
                    .decisions
                    .iter()
                    .any(|given| given.user_id == user.user_id)
            };
            step.assigned_users
                .iter()
                .filter(waits)
                .map(|user| user.name.clone())
        });
        let names = names.collect::<Vec<_>>().join(", ");
        let lead = cx.text_with("approvals.remind.lead", &[("names", names.as_str().into())]);
        let view = cx.entity();
        Ask::new(
            cx.text("approvals.remind.title"),
            cx.text("approvals.action.remind"),
        )
        .careful()
        .width(440.)
        .open(
            move |_, _| div().child(lead.clone()).into_any_element(),
            move |window, cx| {
                view.update(cx, |this, cx| {
                    let input = api::RequestRemindInput {
                        id: this.id.clone(),
                        message: None,
                    };
                    cx.call_in::<RequestRemind>(window, input, |this, answer, window, cx| {
                        match answer {
                            Ok(answer) => {
                                let count = answer.reminded_user_ids.len();
                                toast(
                                    cx.text_with(
                                        "approvals.notice.reminded",
                                        &[("count", count.into())],
                                    ),
                                    window,
                                    cx,
                                );
                                this.read(cx);
                            }
                            Err(error) => toast_problem(&error, window, cx),
                        }
                    });
                });
                true
            },
            window,
            cx,
        );
    }
}

/// Who else is to approve, and where in the chain.
pub(super) struct Approver {
    person: Entity<People>,
    label: Entity<InputState>,
    /// Whether they join the step that is open, instead of one after it.
    beside: bool,
    /// Whether the step that is open goes to somebody whose limit covers the amount. Then nobody joins it.
    limited: bool,
    _heard: Subscription,
}
impl Approver {
    fn new(limited: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = cx.text("approvals.detail.pickApproverPlaceholder");
        let person = cx.new(|cx| People::new(hint, window, cx).one().patient());
        person.focus_handle(cx).focus(window, cx);
        Self {
            _heard: cx.observe(&person, |_, _, cx| cx.notify()),
            person,
            label: cx.new(|cx| InputState::new(window, cx)),
            beside: false,
            limited,
        }
    }
    pub(super) fn chosen(&self, cx: &App) -> Option<String> {
        self.person.read(cx).ids().pop()
    }
}
impl Render for Approver {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let places = vec![
            (false, cx.text("approvals.detail.positionAfter")),
            (true, cx.text("approvals.detail.positionCurrent")),
        ];
        let place = choice_field(
            "approver-place",
            &self.beside,
            places,
            move |beside, _, cx| {
                this.update(cx, |this, cx| {
                    this.beside = beside;
                    cx.notify();
                });
            },
        );
        let person = div()
            .relative()
            .child(self.person.clone())
            .named("approver");
        let label = div()
            .relative()
            .child(input(&self.label, cx))
            .named("step-label");
        let half = |part: gpui::Div| part.flex_1().min_w(px(180.));
        let place = if self.limited {
            half(div().child(cx.text("approvals.detail.positionAfter")))
        } else {
            half(field(cx.text("approvals.detail.addPosition"), place, cx))
        };
        column()
            .gap(px(12.))
            .child(field(cx.text("approvals.detail.pickApprover"), person, cx))
            .child(row().flex_wrap().gap(px(8.)).child(place).child(half(field(
                cx.text("approvals.detail.stepLabel"),
                label,
                cx,
            ))))
    }
}
