//! One request: what it asks for, its way, its discussion, and what this person may do about it.

mod asks;
mod draw;

use crate::{
    about::About,
    answers, decide,
    hold::{Held, Holds},
    materials::Materials,
    model::{Request, RequestComment, RequestGet, RequestSummarize, Summary},
    paper::{self, Paper},
};
use futures_channel::oneshot;
use gpui::{
    App, Context, Entity, EventEmitter, Pixels, ScrollHandle, SharedString, Subscription, Task,
    Window, prelude::*, px,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use ows_api::approvals as api;
use ows_ui::{
    Answer, CallError, Calls, Loaded, Words,
    money::money,
    parts::{confirm, toast, toast_note, toast_problem},
};
use std::{cell::Cell, collections::BTreeSet};

/// Something was done that lists show.
pub struct Changed;

pub struct RequestView {
    about: Entity<About>,
    id: String,
    request: Loaded<Request>,
    materials: Option<Entity<Materials>>,
    summary: Option<Summary>,
    comment: Entity<InputState>,
    /// The words a decision begins with, taken from the summary.
    note: String,
    /// The request written anew, after it was returned.
    paper: Option<(Entity<Paper>, Subscription)>,
    /// Whether it is shown.
    writing: bool,
    /// What has to change, while this person writes it to send the request back.
    back: Option<Entity<TextareaState>>,
    /// Who else is to decide, while they are looked for.
    approver: Option<Entity<asks::Approver>>,
    /// Whether its way is shown and not what it says, where there is no room for both.
    way: bool,
    /// Whether everything that can be done is shown beside the decision.
    more: bool,
    /// Whether the discussion is open.
    talking: bool,
    /// The steps whose notes are shown.
    noted: BTreeSet<String>,
    /// This person decided it just now: what waits next is offered.
    decided: bool,
    busy: bool,
    thinking: bool,
    held: Held,
    scroll: ScrollHandle,
    /// How much room it has at the right of the list, or in a window of its own.
    room: Pixels,
    _heard: [Subscription; 3],
}
impl EventEmitter<Changed> for RequestView {}

impl RequestView {
    pub fn new(
        id: String,
        about: Entity<About>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = cx.text("approvals.detail.commentPlaceholder");
        let comment = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = [
            cx.follow(&["approvals."], Self::heard),
            cx.observe_self(Self::catch_up),
            cx.subscribe_in(&comment, window, |this, _, event, window, cx| {
                match event {
                    InputEvent::PressEnter { .. } => this.post(window, cx),
                    // The button waits until there is something to send.
                    InputEvent::Change => cx.notify(),
                    _ => {}
                }
            }),
        ];
        cx.observe(&about, |_, _, cx| cx.notify()).detach();
        let mut this = Self {
            about,
            id,
            request: Loaded::Waiting,
            materials: None,
            summary: None,
            comment,
            note: String::new(),
            paper: None,
            writing: false,
            back: None,
            approver: None,
            way: false,
            more: false,
            talking: false,
            noted: BTreeSet::new(),
            decided: false,
            busy: false,
            thinking: false,
            held: Held::default(),
            scroll: ScrollHandle::new(),
            room: px(0.),
            _heard: heard,
        };
        this.read(cx);
        this
    }

    /// What it is called, once it is read.
    pub fn called(&self) -> Option<SharedString> {
        Some(self.request.ready()?.title.clone().into())
    }
    /// Its place is to close. A request that is being written anew is given up only by the person, whom it asks where
    /// they see it.
    pub fn leave(
        &mut self,
        asks: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Task<bool>> {
        let (paper, _) = self.paper.as_ref().filter(|_| self.writing)?;
        if !paper.read(cx).is_dirty() {
            return None;
        }
        if !asks {
            return Some(Task::ready(false));
        }
        let (tell, answer) = oneshot::channel();
        let tell = Cell::new(Some(tell));
        confirm(
            cx.text("ui.discard.title"),
            cx.text("ui.discard.lead"),
            cx.text("ui.discard"),
            true,
            move |_, _| {
                if let Some(tell) = tell.take() {
                    tell.send(()).ok();
                }
            },
            window,
            cx,
        );
        Some(cx.spawn(async move |this, cx| {
            let agreed = answer.await.is_ok();
            if agreed {
                this.update(cx, |this, _| (this.paper, this.writing) = (None, false))
                    .ok();
            }
            agreed
        }))
    }

    /// Shows it as it is now. What was said of it before it moved on is put away.
    fn follow(&mut self, request: Request, cx: &mut Context<Self>) {
        if self
            .request
            .ready()
            .is_some_and(|known| moved(known, &request))
        {
            self.summary = None;
            self.decided &= !request.can_decide;
            // It is written anew from what it says now.
            if request.can_resubmit && !self.writing {
                self.paper = None;
            }
        }
        self.show(request, cx);
    }
    fn show(&mut self, request: Request, cx: &mut Context<Self>) {
        let known = self.request.ready();
        let same = known.is_some_and(|known| {
            known.attachments == request.attachments
                && known.related_request_ids == request.related_request_ids
        });
        if !same {
            let (files, requests) = (
                request.attachments.clone(),
                request.related_request_ids.clone(),
            );
            let some = !files.is_empty() || !requests.is_empty();
            self.materials =
                some.then(|| cx.new(|cx| Materials::new(files, requests, false, None, cx)));
        }
        let people = answers::people(&request);
        self.about.update(cx, |about, cx| about.learn(people, cx));
        self.request = Loaded::Ready(request);
        cx.notify();
    }

    fn step(&self) -> Option<String> {
        let steps = &self.request.ready()?.steps;
        steps
            .iter()
            .find(|step| step.status == "active")
            .map(|step| step.id.clone())
    }

    /// Shows what an act left behind, and says so.
    fn took(
        &mut self,
        answer: Answer<Request>,
        done: &str,
        decided: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        match answer {
            Ok(request) => {
                self.summary = None;
                self.note.clear();
                (self.back, self.approver) = (None, None);
                self.decided |= decided;
                self.show(request, cx);
                toast(cx.text(done), window, cx);
                cx.emit(Changed);
            }
            Err(error) if decide::moved_on(&error) => {
                self.summary = None;
                self.note.clear();
                (self.back, self.approver) = (None, None);
                self.read(cx);
                toast_note(cx.text("approvals.notice.changed"), window, cx);
                cx.emit(Changed);
            }
            Err(error) => toast_problem(&error, window, cx),
        }
        cx.notify();
    }

    fn post(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let body = self.comment.read(cx).value().trim().to_owned();
        if body.is_empty() || self.busy {
            return;
        }
        self.busy = true;
        let input = api::RequestCommentInput {
            id: self.id.clone(),
            body,
        };
        cx.call_in::<RequestComment>(window, input, |this, answer, window, cx| {
            this.busy = false;
            match answer {
                Ok(comment) => {
                    this.comment
                        .update(cx, |field, cx| field.set_value("", window, cx));
                    if let Some(request) = this.request.ready_mut()
                        && !request.comments.iter().any(|known| known.id == comment.id)
                    {
                        request.comments.push(comment);
                    }
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            cx.notify();
        });
    }

    fn summarize(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.thinking = true;
        cx.notify();
        let input = api::RequestSummarizeInput {
            id: self.id.clone(),
            draft_comment: Some(true),
        };
        cx.call_in::<RequestSummarize>(window, input, |this, answer, window, cx| {
            this.thinking = false;
            match answer {
                Ok(summary) => {
                    this.summary = Some(summary);
                    this.scroll.set_offset(gpui::point(px(0.), px(0.)));
                }
                Err(error) => toast_problem(&error, window, cx),
            }
            cx.notify();
        });
    }

    /// Opens the request to be written anew and sent again, or puts it away. What was written stays in it.
    fn write_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.writing = !self.writing;
        if self.writing {
            self.way = false;
            self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        }
        cx.notify();
        if self.paper.is_some() {
            return;
        }
        let Some(request) = self.request.ready().cloned() else {
            return;
        };
        let about = self.about.clone();
        let paper = cx.new(|cx| Paper::again(request, about, window, cx));
        let heard = cx.subscribe_in(&paper, window, |this, _, said, window, cx| match said {
            paper::Said::Sent(request) => {
                (this.paper, this.writing) = (None, false);
                this.took(
                    Ok(request.as_ref().clone()),
                    "approvals.notice.resubmitted",
                    false,
                    window,
                    cx,
                );
            }
            paper::Said::Left => {
                this.writing = false;
                cx.notify();
            }
        });
        self.paper = Some((paper, heard));
    }
}

impl Holds for RequestView {
    fn held(&mut self) -> &mut Held {
        &mut self.held
    }
    fn decides(&self) -> bool {
        self.busy || self.writing || self.back.is_some() || self.approver.is_some()
    }
    fn read(&mut self, cx: &mut Context<Self>) {
        let input = api::RequestGetInput {
            id: self.id.clone(),
        };
        let name = self.id.clone();
        cx.read::<RequestGet>(&name, input, |this, answer, cx| match answer {
            Ok(request) => this.follow(request, cx),
            // What this person may not read any more is not left on the screen.
            Err(error) if matches!(&error, CallError::Refused(refused) if matches!(refused.code.as_str(), "not_found" | "forbidden")) => {
                this.request = Loaded::Failed(error);
            }
            Err(error) => this.request.take(Err(error)),
        });
    }
}

/// Whether a request went on since it was read: a comment alone does not change what is decided.
fn moved(known: &Request, now: &Request) -> bool {
    known.status != now.status
        || known.updated_at != now.updated_at
        || known.can_decide != now.can_decide
        || known.steps != now.steps
}

/// The amount a request asks for, written out.
pub fn sum_of(request: &Request, cx: &App) -> Option<SharedString> {
    let (sum, currency) = request.form_schema.as_ref()?.amount(&request.form_values)?;
    Some(money(sum, currency.as_deref(), cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comment_alone_moves_no_request_on() {
        let known = Request {
            status: "pending".into(),
            can_decide: true,
            ..Default::default()
        };
        let mut now = known.clone();
        now.comments = Default::default();
        assert!(!moved(&known, &now));
        now.can_decide = false;
        assert!(moved(&known, &now), "somebody else has decided this step");
        let now = Request {
            status: "returned".into(),
            ..known.clone()
        };
        assert!(moved(&known, &now));
    }
}
