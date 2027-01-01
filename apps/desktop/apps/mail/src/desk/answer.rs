//! An answer written where the mail lies. A mail goes out for good, so its button says what it does, and Enter only
//! breaks the line; it is held back for as long as it can be undone.

use super::{
    Inbox, Writing,
    letter::{Letter, Prepared, answered, others, re, said},
    marked, thread_of,
};
use crate::{act::Act, known::Message};
use gpui::{App, AppContext, Context, Entity, SharedString, Subscription, Window};
use gpui_component::input::{InputEvent, TextareaState};
use ows_api::mail::{
    DraftSave, DraftSaveInput, DraftSend, DraftSendInput, MessageMark, MessageReply,
    MessageReplyInput, OutboxGet, OutboxGetInput, OutboxUndo, OutboxUndoInput, ThreadGet,
};
use ows_client::{Api, CallError, api::Answer, new_id};
use ows_ui::{
    Calls, Words,
    parts::{toast_note, toast_problem, toast_with},
};
use std::{rc::Rc, time::Duration};

/// How long after an answer went out the mail server is asked what became of it.
const LATER: Duration = Duration::from_secs(6);

/// The field an answer is written in, and what it is for: the mail, and the draft it began with.
pub struct Field {
    pub place: (String, Option<String>),
    pub text: Entity<TextareaState>,
    _heard: Subscription,
}
/// A try to send, of which no answer came.
#[derive(Clone)]
pub struct Try {
    send: String,
    text: String,
    draft: Option<String>,
}
/// An answer that waits until it can no longer be taken back.
struct Held {
    send: String,
    remaining: Duration,
}
enum Failed {
    /// The sender asks for replies elsewhere: the person says it again, now that they know.
    Goes,
    /// Other words went out before.
    Already,
    Call(CallError),
}
impl From<CallError> for Failed {
    fn from(error: CallError) -> Self {
        Self::Call(error)
    }
}
/// What is sent, and what is known of it.
struct Order {
    mailbox: String,
    message: String,
    from: String,
    text: String,
    draft: Option<Prepared>,
    known: Option<Message>,
    last: Option<Try>,
}
/// What holds whether it went or not.
struct Told {
    /// To whom it goes.
    name: String,
    /// The mail in full, where it was read for this.
    mail: Option<Message>,
    /// The draft as it is kept now.
    used: Option<Prepared>,
    tried: Option<Try>,
}

/// Answers as Mail itself does. It waits for the server, so it runs beside the window.
fn send(api: &Api, order: Order) -> (Told, Result<Held, Failed>) {
    let mut told = Told {
        name: order.from.clone(),
        mail: None,
        used: order.draft.clone(),
        tried: order.last.clone(),
    };
    let ended = go(api, order, &mut told);
    (told, ended)
}
fn go(api: &Api, order: Order, told: &mut Told) -> Result<Held, Failed> {
    let Order {
        mailbox,
        message,
        from,
        text,
        draft,
        known,
        last,
    } = order;
    let mail = match (&draft, known) {
        (Some(draft), _) => {
            if let Some(name) = draft.others(&from) {
                told.name = name;
            }
            None
        }
        (None, Some(mail)) => {
            if let Some(name) = others(&answered(&mail, &mailbox), &from) {
                told.name = name;
            }
            Some(mail)
        }
        (None, None) => {
            let mail = full(api, &mailbox, &message)?;
            told.mail = Some(mail.clone());
            if let Some(name) = others(&answered(&mail, &mailbox), &from) {
                told.name = name;
                return Err(Failed::Goes);
            }
            Some(mail)
        }
    };
    let begun = draft.as_ref().map(|draft| &draft.id);
    let mut send = last.as_ref().map_or_else(new_id, |last| last.send.clone());
    // The same words again are the same reply to the server. Before other words go out, a try that did arrive is taken
    // back.
    if let Some(last) = &last
        && (last.text != text || last.draft.as_ref() != begun)
    {
        let input = OutboxUndoInput {
            mailbox: mailbox.clone(),
            send: send.clone(),
        };
        match api.call::<OutboxUndo>(&input) {
            Ok(_) => send = new_id(),
            Err(error) if error.code() == "not_found" => {}
            Err(error) if error.code() == "conflict" => {
                told.tried = None;
                return Err(Failed::Already);
            }
            Err(error) => return Err(error.into()),
        }
    }
    let tried = |draft: Option<String>| Try {
        send: send.clone(),
        text: text.clone(),
        draft,
    };
    let held = |send: String, remaining: Option<i64>| Held {
        send,
        remaining: Duration::from_millis(remaining.unwrap_or(0).max(0).unsigned_abs()),
    };
    if let Some(mut draft) = draft {
        if text != said(&draft.text) {
            let input = DraftSaveInput {
                mailbox: mailbox.clone(),
                draft: Some(draft.id),
                to: Some(draft.to),
                cc: Some(draft.cc),
                bcc: Some(draft.bcc),
                subject: Some(draft.subject),
                text: Some(text.clone()),
                attachments: Some(vec![]),
                keep: Some(draft.files),
                ..Default::default()
            };
            draft = Prepared::kept(api.call::<DraftSave>(&input)?.draft, text.clone());
        }
        told.used = Some(draft.clone());
        told.tried = Some(tried(Some(draft.id.clone())));
        let input = DraftSendInput {
            undo: Some(true),
            mailbox,
            draft: draft.id,
            send: Some(send.clone()),
            ..Default::default()
        };
        let sent = api.call::<DraftSend>(&input)?;
        return Ok(held(sent.send, sent.remaining_ms));
    }
    let Some(mail) = mail else {
        return Err(Failed::Goes);
    };
    let to = answered(&mail, &mailbox);
    let group = mail.group_addresses.unwrap_or_default();
    let of_group = to.first().is_none_or(|to| !group.contains(to));
    told.tried = Some(tried(None));
    let input = MessageReplyInput {
        undo: Some(true),
        mailbox,
        message,
        to: Some(to),
        cc: Some(vec![]),
        bcc: Some(vec![]),
        subject: Some(re(&mail.subject)),
        group_from: mail.reply_from.filter(|_| of_group),
        send: Some(send.clone()),
        text: Some(text.clone()),
        attachments: Some(vec![]),
        ..Default::default()
    };
    let sent = api.call::<MessageReply>(&input)?;
    Ok(held(sent.send, sent.remaining_ms))
}
/// One mail of a conversation in full.
fn full(api: &Api, mailbox: &str, id: &str) -> Answer<Message> {
    let thread = api.call::<ThreadGet>(&thread_of(mailbox, id))?;
    let mut messages = thread.messages.into_iter();
    let mail = messages.find(|message| message.id == id);
    Ok(mail.unwrap_or_default())
}

impl Inbox {
    /// Begins to answer a mail, or goes on where that was left.
    pub(super) fn begin(&mut self, letter: &Rc<Letter>, cx: &mut Context<Self>) {
        let Some(mailbox) = letter.mailbox.clone() else {
            return;
        };
        let written = self.typed.get(&letter.key).cloned();
        self.writing = Some(written.unwrap_or_else(|| Writing {
            letter: letter.clone(),
            text: None,
            draft: None,
        }));
        (self.field, self.begins) = (None, true);
        cx.notify();
        let (key, id) = (letter.key.clone(), letter.id.clone());
        let mailbox = mailbox.address.clone();
        cx.work(
            move |api| full(&api, &mailbox, &id),
            move |view, answer, cx| {
                if let Ok(mail) = answer {
                    view.full.insert(key, mail);
                    cx.notify();
                }
            },
        );
    }
    fn typing(&mut self, letter: &Rc<Letter>, text: String, draft: Option<Prepared>) {
        let own = Writing {
            letter: letter.clone(),
            text: Some(text),
            draft,
        };
        self.typed.insert(letter.key.clone(), own.clone());
        self.writing.get_or_insert(own);
    }
    /// What was written stays, unless another mail is being answered by now: then it waits at its own.
    fn keep(&mut self, own: Writing) {
        self.typed.insert(own.letter.key.clone(), own.clone());
        let other = self.writing.as_ref();
        if other.is_none_or(|other| other.letter.key == own.letter.key) {
            self.writing = Some(own);
        }
        self.field = None;
    }
    /// The answer is given up, or was sent.
    pub(super) fn drop_answer(&mut self, key: &str, cx: &mut Context<Self>) {
        self.typed.remove(key);
        self.writing.take_if(|writing| writing.letter.key == key);
        self.field.take_if(|field| field.place.0 == key);
        cx.notify();
    }

    /// The field for an answer to this mail, which is made when it is first drawn. `start` is what stands in it then.
    pub(super) fn field(
        &mut self,
        letter: &Rc<Letter>,
        draft: Option<&Prepared>,
        start: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextareaState> {
        let place = (letter.key.clone(), draft.map(|draft| draft.id.clone()));
        if let Some(field) = self.field.as_ref().filter(|field| field.place == place) {
            return field.text.clone();
        }
        let hint = cx.text("mail.desk.write");
        let start = SharedString::from(start.to_owned());
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(hint)
                .default_value(start)
        });
        if std::mem::take(&mut self.begins) {
            text.update(cx, |text, cx| text.focus(window, cx));
        }
        let (letter, draft) = (letter.clone(), draft.cloned());
        let heard = cx.subscribe_in(
            &text,
            window,
            move |view, text, event, window, cx| match event {
                InputEvent::Change => {
                    let text = text.read(cx).value().to_string();
                    view.typing(&letter, text, draft.clone());
                    cx.notify();
                }
                InputEvent::PressEnter {
                    secondary: true, ..
                } => view.reply(&letter, draft.clone(), window, cx),
                _ => {}
            },
        );
        self.field = Some(Field {
            place,
            text: text.clone(),
            _heard: heard,
        });
        text
    }

    /// Answers as Web Mail does: to where the sender asks for replies.
    pub(super) fn reply(
        &mut self,
        letter: &Rc<Letter>,
        draft: Option<Prepared>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.field.as_ref().map(|field| field.text.read(cx).value());
        let text = text.unwrap_or_default().trim().to_owned();
        let Some(mailbox) = letter.mailbox.clone() else {
            return;
        };
        if text.is_empty() || self.busy.is_some() {
            return;
        }
        if !ows_ui::workspace::Online::SendMail.allow(cx) {
            return;
        }
        self.busy = Some("send");
        cx.notify();
        let thread = self.thread.as_ref().filter(|(key, _)| *key == letter.key);
        let open = thread.and_then(|(_, all)| all.iter().find(|mail| mail.id == letter.id));
        let known = open.or(self.full.get(&letter.key)).cloned();
        let order = Order {
            mailbox: mailbox.address.clone(),
            message: letter.id.clone(),
            from: letter.from.clone(),
            text: text.clone(),
            draft: draft.clone(),
            known,
            last: self.tries.get(&letter.key).cloned(),
        };
        let letter = letter.clone();
        cx.work_in(
            window,
            move |api| send(&api, order),
            move |view, (told, ended), window, cx| {
                view.busy = None;
                let key = letter.key.clone();
                if let Some(mail) = told.mail {
                    view.full.insert(key.clone(), mail);
                }
                let again = Writing {
                    letter: letter.clone(),
                    text: Some(text),
                    draft: told.used.clone(),
                };
                match ended {
                    Ok(held) => {
                        view.tries.remove(&key);
                        let drafts = [draft, told.used].into_iter().flatten();
                        view.leaving = drafts.map(|draft| draft.id).collect();
                        view.went(again, held, told.name, window, cx);
                    }
                    Err(failed) => {
                        match told.tried {
                            Some(tried) => view.tries.insert(key, tried),
                            None => view.tries.remove(&key),
                        };
                        // Kept but not sent: the draft has another id since, and the next try has to name that one.
                        if told.used != draft {
                            view.keep(again);
                        }
                        let name = [("name", told.name.into())];
                        match failed {
                            Failed::Goes => {
                                toast_note(cx.text_with("mail.desk.goes", &name), window, cx);
                            }
                            Failed::Already => {
                                toast_note(cx.text_with("mail.desk.already", &name), window, cx);
                            }
                            Failed::Call(error) => toast_problem(&error, window, cx),
                        }
                        view.read(cx);
                    }
                }
            },
        );
    }
    /// An answer is on its way: the mail is read, and the answer can be taken back for a while.
    fn went(
        &mut self,
        own: Writing,
        held: Held,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let letter = own.letter.clone();
        let Some(mailbox) = letter.mailbox.clone() else {
            return;
        };
        self.drop_answer(&letter.key, cx);
        self.front = Some(letter.key.clone());
        let reads = letter.unread && letter.may(Act::Read);
        if reads {
            self.seen(&letter.key, false);
            let read = marked(&mailbox.address, &letter.id, true);
            cx.call::<MessageMark>(read, |view, answer, cx| {
                if answer.is_err() {
                    view.read(cx);
                }
            });
        }
        self.watch(&mailbox.address, &held, name.clone(), window, cx);
        let input = OutboxUndoInput {
            mailbox: mailbox.address.clone(),
            send: held.send,
        };
        let unread = reads.then(|| marked(&mailbox.address, &letter.id, false));
        let this = cx.weak_entity();
        let undo = move |window: &mut Window, cx: &mut App| {
            let (input, unread, own) = (input.clone(), unread.clone(), own.clone());
            let _ = this.update(cx, |_, cx| {
                cx.work_in(
                    window,
                    move |api| {
                        api.call::<OutboxUndo>(&input)?;
                        if let Some(unread) = unread {
                            let _ = api.call::<MessageMark>(&unread);
                        }
                        Ok(())
                    },
                    move |view, answer: Answer<()>, window, cx| {
                        match answer {
                            Ok(()) => {
                                view.leaving.clear();
                                view.begins = true;
                                view.keep(own);
                            }
                            Err(error) => toast_problem(&error, window, cx),
                        }
                        view.read(cx);
                    },
                );
            });
        };
        let said = cx.text_with("mail.desk.sent", &[("name", name.into())]);
        toast_with(said, cx.text("ui.undo"), undo, window, cx);
    }
    /// The mail server is only asked once undoing is over. What it refuses then must not pass in silence.
    fn watch(
        &self,
        mailbox: &str,
        held: &Held,
        name: String,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let input = OutboxGetInput {
            mailbox: mailbox.to_owned(),
            send: held.send.clone(),
        };
        let wait = held.remaining + LATER;
        let watch = cx.spawn_in(window, async move |view, cx| {
            cx.background_executor().timer(wait).await;
            let _ = view.update_in(cx, |_, window, cx| {
                cx.call_in::<OutboxGet>(window, input, move |view, answer, window, cx| {
                    let refused = answer.is_ok_and(|now| {
                        let outcome = now
                            .outcome
                            .is_some_and(|outcome| outcome.state == "refused");
                        now.error.is_some() || outcome
                    });
                    if refused {
                        view.leaving.clear();
                        let name = [("name", name.into())];
                        toast_note(cx.text_with("mail.desk.unsent", &name), window, cx);
                        cx.notify();
                    }
                });
            });
        });
        watch.detach();
    }
}
