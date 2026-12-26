//! What the widget does: handing over a task, deciding what the secretary brings, stopping it and taking back.

use super::{
    Asked, Line, Secretary, now,
    read::Waiting,
    reckon::{Kind, Way},
};
use gpui::{App, AppContext, Context, SharedString, Window};
use ows_api::copilot::{
    AgentResume, AgentResumeInput, AgentWake, AgentWakeInput, PendingchangeConfirm,
    PendingchangeConfirmInput, PendingchangeDiscard, PendingchangeDiscardInput,
    PendingchangeRequestchanges, PendingchangeRequestchangesInput, PendingchangeUndo,
    PendingchangeUndoInput, RunCancel, RunCancelInput,
};
use ows_client::api::Api;
use ows_ui::{
    Answer, Calls, Words,
    desk::{Write, Wrote},
    parts::{toast, toast_note, toast_problem, toast_with},
};
use serde_json::json;

impl Secretary {
    /// Does one thing in the workspace. What went wrong is said, and `then` hears of it too.
    pub(super) fn act<T: Send + 'static>(
        &mut self,
        by: String,
        window: &Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Api) -> Answer<T> + Send + 'static,
        then: impl FnOnce(&mut Self, Option<T>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.busy.is_some() || self.frame.sample {
            return;
        }
        self.busy = Some(by);
        cx.notify();
        cx.work_in(
            window,
            move |api| work(&api),
            move |this, answer, window, cx| {
                this.busy = None;
                if let Err(error) = &answer {
                    toast_problem(error, window, cx);
                }
                then(this, answer.ok(), window, cx);
                this.changed(cx);
            },
        );
    }
    /// It is decided, and no longer waits.
    pub(super) fn gone(&mut self, id: &str) {
        if let Some(found) = self.found.ready_mut() {
            found.items.retain(|item| item.id != id);
        }
    }
    pub(super) fn hand_over(&mut self, text: String, window: &Window, cx: &mut Context<Self>) {
        let task = text.clone();
        self.asked = Some(Asked { text, at: now(cx) });
        self.act(
            "ask".to_owned(),
            window,
            cx,
            |api| wake(api, task),
            |this, taken, window, cx| {
                if taken.is_none() {
                    this.asked = None;
                }
                let write = this.give.write.clone();
                write.update(cx, |write, cx| write.sent(taken.is_some(), window, cx));
            },
        );
    }
    pub(super) fn accept(&mut self, each: &Waiting, window: &Window, cx: &mut Context<Self>) {
        let input = PendingchangeConfirmInput {
            id: each.id.clone(),
            from_card: Some(true),
            ..PendingchangeConfirmInput::default()
        };
        let each = each.clone();
        self.act(
            format!("yes {}", each.id),
            window,
            cx,
            move |api| api.call::<PendingchangeConfirm>(&input),
            move |this, answer, window, cx| {
                let Some(answer) = answer else {
                    return;
                };
                if answer.status == "conflict" {
                    return toast_note(cx.text("copilot.pending.conflict"), window, cx);
                }
                this.gone(&each.id);
                let wish = each.kind == Kind::Wish;
                let said = if wish {
                    "copilot.desk.allowed"
                } else {
                    "copilot.desk.accepted"
                };
                let said = cx.text_with(said, &[("title", each.title.into())]);
                if wish || !each.can_undo {
                    return toast(said, window, cx);
                }
                let ways = vec![Way::Change(each.id, "pending_change")];
                offer_undo(said, window, cx, move |this, window, cx| {
                    this.go_back(ways.clone(), None, window, cx);
                });
            },
        );
    }
    pub(super) fn refuse(&mut self, each: &Waiting, window: &Window, cx: &mut Context<Self>) {
        let (id, title) = (each.id.clone(), each.title.clone());
        let input = PendingchangeDiscardInput {
            id: id.clone(),
            reason: None,
        };
        self.act(
            format!("no {id}"),
            window,
            cx,
            move |api| api.call::<PendingchangeDiscard>(&input),
            move |this, answer, window, cx| {
                if answer.is_some() {
                    this.gone(&id);
                    let given = [("title", title.into())];
                    toast(cx.text_with("copilot.desk.refused", &given), window, cx);
                }
            },
        );
    }
    /// Asks what should change before a draft is sent back.
    pub(super) fn note(&mut self, each: &Waiting, window: &mut Window, cx: &mut Context<Self>) {
        let label = cx.text("copilot.desk.change");
        let action = cx.text("copilot.desk.sendBack");
        let frame = self.frame;
        let write = cx.new(|cx| Write::new(frame, label, action, "arrow_upward", "", window, cx));
        write.update(cx, |write, cx| write.focus(window, cx));
        let id = each.id.clone();
        let each = each.clone();
        let heard =
            cx.subscribe_in(
                &write,
                window,
                move |this, write, wrote, window, cx| match wrote {
                    Wrote::Cancel => {
                        this.noting = None;
                        cx.notify();
                    }
                    Wrote::Send(_) if this.busy.is_some() => {
                        write.update(cx, |write, cx| write.sent(false, window, cx));
                    }
                    Wrote::Send(note) => this.send_back(&each, note.clone(), window, cx),
                },
            );
        let line = Line {
            write,
            _heard: heard,
        };
        self.noting = Some((id, line));
        cx.notify();
    }
    /// Sends a draft back with what to change, and has the secretary start on it: the note alone would lie there until
    /// its next round.
    pub(super) fn send_back(
        &mut self,
        each: &Waiting,
        note: String,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let (id, title) = (each.id.clone(), each.title.clone());
        let name = each.name.clone().unwrap_or_else(|| title.clone());
        let given = [("name", name.into()), ("note", note.clone().into())];
        let task = cx.text_with("copilot.desk.redo", &given).to_string();
        let asked = Asked {
            text: task.clone(),
            at: now(cx),
        };
        let input = PendingchangeRequestchangesInput {
            id: id.clone(),
            note,
        };
        self.act(
            format!("back {id}"),
            window,
            cx,
            move |api| {
                api.call::<PendingchangeRequestchanges>(&input)?;
                Ok(wake(api, task).is_ok())
            },
            move |this, started, window, cx| {
                let Some(started) = started else {
                    if let Some((_, line)) = &this.noting {
                        let write = line.write.clone();
                        write.update(cx, |write, cx| write.sent(false, window, cx));
                    }
                    return;
                };
                this.noting = None;
                this.gone(&id);
                if started {
                    this.asked = Some(asked);
                }
                let said = if started {
                    "copilot.desk.returned"
                } else {
                    "copilot.desk.returnedLater"
                };
                let said = cx.text_with(said, &[("title", title.into())]);
                toast(said, window, cx);
            },
        );
    }
    pub(super) fn stop(
        &mut self,
        id: String,
        title: SharedString,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.act(
            "stop".to_owned(),
            window,
            cx,
            move |api| api.call::<RunCancel>(&RunCancelInput { id }),
            move |this, answer, window, cx| {
                if answer.is_none() {
                    return;
                }
                this.asked = None;
                let given = [("title", title.clone().into())];
                let said = cx.text_with("copilot.desk.stopped", &given);
                offer_undo(said, window, cx, move |this, window, cx| {
                    let task = title.to_string();
                    let text = task.clone();
                    let at = now(cx);
                    this.act(
                        "ask".to_owned(),
                        window,
                        cx,
                        |api| wake(api, task),
                        move |this, taken, _, _| {
                            this.asked = taken.map(|()| Asked { text, at });
                        },
                    );
                });
            },
        );
    }
    /// Takes back what it did, step by step. `title` is what to say then, where the person has not just been told.
    pub(super) fn go_back(
        &mut self,
        ways: Vec<Way>,
        title: Option<(String, String)>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let by = title.as_ref().map_or("", |(id, _)| id);
        self.act(
            format!("undo {by}"),
            window,
            cx,
            move |api| {
                for way in ways {
                    match way {
                        Way::Operation(operation) => {
                            let input = json!({ "operation": operation });
                            api.call_value("identity.activity.undo", &input)?;
                        }
                        Way::Change(id, kind) => {
                            api.call::<PendingchangeUndo>(&PendingchangeUndoInput {
                                id,
                                kind: Some(kind.to_owned()),
                            })?;
                        }
                    }
                }
                Ok(())
            },
            |_, done, window, cx| {
                if let Some((_, title)) = title.filter(|_| done.is_some()) {
                    let given = [("title", title.into())];
                    toast(cx.text_with("copilot.desk.undone", &given), window, cx);
                }
            },
        );
    }
    pub(super) fn resume(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.act(
            "resume".to_owned(),
            window,
            cx,
            |api| api.call::<AgentResume>(&AgentResumeInput::default()),
            |_, _, _, _| {},
        );
    }
}
/// Hands the secretary a task, on which it starts at once.
fn wake(api: &Api, task: String) -> Answer<()> {
    let task = Some(task);
    api.call::<AgentWake>(&AgentWakeInput { task }).map(drop)
}
/// Says what was done, with a way back.
fn offer_undo(
    said: SharedString,
    window: &mut Window,
    cx: &mut Context<Secretary>,
    undo: impl Fn(&mut Secretary, &mut Window, &mut Context<Secretary>) + 'static,
) {
    let this = cx.entity().downgrade();
    let label = cx.text("copilot.desk.undo");
    let undo = move |window: &mut Window, cx: &mut App| {
        let _ = this.update(cx, |this, cx| undo(this, window, cx));
    };
    toast_with(said, label, undo, window, cx);
}
