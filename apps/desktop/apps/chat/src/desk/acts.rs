//! What the person does in the widget: answering, a thumb, marking as read, and taking each of them back.

use super::{
    Kept, LINGER, Messages, Said, Written, last_of,
    talk::{LIKE, Talk},
};
use crate::{
    sending::new_id,
    wire::{ListPosts, Post, React, Room, SendPost, Unreact},
};
use gpui::{App, AppContext, Context, Entity, Focusable, SharedString, Window};
use ows_api::chat;
use ows_client::{CallError, api::Answer};
use ows_ui::{
    Calls, Words, Workspace,
    desk::{Size, Write, Wrote},
    parts::{toast, toast_problem, toast_with},
};
use std::rc::Rc;

/// What the person does here.
impl Messages {
    pub fn hold(&mut self, room: &str, cx: &mut Context<Self>) {
        self.lingers = None;
        self.front = Some(room.to_owned());
        cx.notify();
    }
    /// Goes back to everyone. `from` is the conversation whose bubble the keyboard goes back to.
    pub fn leave(&mut self, from: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.lingers = None;
        self.said = None;
        if !self.stays() {
            (self.front, self.kept) = (None, None);
            if let Some(room) = from {
                self.written = None;
                self.left.1 = Some(room.to_owned());
                window.focus(&self.left.0, cx);
            }
        }
        cx.notify();
    }
    fn linger(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.lingers = Some(cx.spawn_in(window, async move |view, cx| {
            cx.background_executor().timer(LINGER).await;
            let _ = view.update_in(cx, |view, window, cx| {
                // The task that ends here must not be dropped while it runs.
                if let Some(task) = view.lingers.take() {
                    task.detach();
                }
                view.leave(None, window, cx);
            });
        }));
    }
    /// The line for a conversation, which is made when it is first drawn.
    pub fn line_for(
        &mut self,
        talk: &Talk,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Write> {
        let room = &talk.room.id;
        let kept = self.kept.take_if(|kept| kept.room == *room);
        if let Some(written) = &self.written
            && written.room == *room
            && kept.is_none()
        {
            return written.line.clone();
        }
        let name = |id: &str| cx.text_with(id, &[("name", (&*talk.name).into())]);
        let (label, action) = (name("chat.desk.replyTo"), name("chat.desk.send"));
        let small = self.frame.size == Size::Small;
        let hint = small.then(|| cx.text("chat.desk.reply"));
        let focus = focus || kept.as_ref().is_some_and(|kept| kept.focus);
        let text = kept.map(|kept| kept.text).unwrap_or_default();
        let frame = self.frame;
        let line = cx.new(|cx| {
            let line = Write::new(frame, label, action, "arrow_upward", text, window, cx);
            let line = line.most(4096);
            match hint {
                Some(hint) => line.hint(hint),
                None => line,
            }
        });
        if focus {
            line.update(cx, |line, cx| line.focus(window, cx));
        }
        let heard = cx.subscribe_in(&line, window, {
            let room = room.clone();
            move |view, _, event, window, cx| match event {
                Wrote::Send(text) => view.reply(&room, text.clone(), window, cx),
                Wrote::Cancel => view.leave(Some(&room), window, cx),
            }
        });
        // Words that are being written keep their conversation in place, whatever comes in meanwhile.
        let typed = cx.observe(&line, {
            let room = room.clone();
            move |view, line, cx| {
                if !view.frame.sample && !line.read(cx).said(cx).is_empty() {
                    view.hold(&room, cx);
                }
            }
        });
        // Nothing was written after all: the place is free again for whoever writes next.
        let handle = line.focus_handle(cx);
        let left = cx.on_blur(&handle, window, move |view, window, cx| {
            let small = view.frame.size == Size::Small && view.said.is_none();
            let line = view.written.as_ref().map(|written| written.line.read(cx));
            if small && line.is_some_and(|line| line.said(cx).trim().is_empty()) {
                view.leave(None, window, cx);
            }
        });
        self.written = Some(Written {
            room: room.clone(),
            line: line.clone(),
            _heard: [heard, typed, left],
        });
        line
    }

    pub fn talk(&self, room: &str) -> Option<Rc<Talk>> {
        let said = self.said.as_ref().map(|said| &said.talk);
        let mut all = self.talks.iter().chain(said);
        all.find(|talk| talk.room.id == room).cloned()
    }
    /// The conversation is read, and `last` was said there where something was.
    pub fn settle(&mut self, room: &str, last: Option<&Post>, cx: &mut Context<Self>) {
        let rooms = self.rooms.ready_mut().into_iter().flatten();
        for Room(room) in rooms.filter(|one| one.id == room) {
            (room.unread, room.mentions, room.marked_unread) = (0, 0, Some(false));
            if let Some(post) = last {
                room.last_activity_at = Some(post.sent_at);
                room.last = Some(last_of(post));
            }
        }
        self.tell(cx);
        cx.notify();
    }
    pub fn failed(&mut self, error: &CallError, window: &mut Window, cx: &mut Context<Self>) {
        toast_problem(error, window, cx);
        self.read(cx);
    }
    /// Says what was done, with what takes it back.
    fn offer(
        &self,
        id: &str,
        talk: &Rc<Talk>,
        undo: impl Fn(&mut Self, Rc<Talk>, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = cx.text_with(id, &[("name", (&*talk.name).into())]);
        let (view, talk) = (cx.weak_entity(), talk.clone());
        let undo = move |window: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |view, cx| undo(view, talk.clone(), window, cx));
        };
        toast_with(text, cx.text("ui.undo"), undo, window, cx);
    }

    fn reply(&mut self, room: &str, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.written.as_ref().map(|written| written.line.clone());
        let Some(talk) = self.talk(room).filter(|_| !self.busy && !self.frame.sample) else {
            if let Some(line) = line {
                line.update(cx, |line, cx| line.sent(false, window, cx));
            }
            return;
        };
        self.busy = true;
        self.hold(room, cx);
        let id = new_id();
        self.said = Some(Said {
            talk: talk.clone(),
            id: id.clone(),
            text: Some(text.clone().into()),
        });
        let me = &Workspace::of(cx).me;
        let input = chat::MessageSendInput {
            conversation: room.to_owned(),
            text: Some(text.clone()),
            id: Some(id.clone()),
            expected_workspace: me.workspace.as_ref().map(|workspace| workspace.id.clone()),
            expected_user: Some(me.user.id.clone()),
            ..Default::default()
        };
        let reads = talk.waiting.then(|| all_of(room));
        cx.work_in(
            window,
            move |api| {
                let post = api.call::<SendPost>(&input)?;
                // It was said: a mark that did not come through is no reason to call it undone.
                let read = reads.is_none_or(|reads| api.call::<chat::ReadMark>(&reads).is_ok());
                Ok((post, read))
            },
            move |view, answer: Answer<(Post, bool)>, window, cx| {
                view.busy = false;
                if let Some(line) = line {
                    line.update(cx, |line, cx| line.sent(answer.is_ok(), window, cx));
                }
                let (post, read) = match answer {
                    Ok(answer) => answer,
                    Err(error) => {
                        view.said = None;
                        return view.failed(&error, window, cx);
                    }
                };
                view.settle(&talk.room.id, Some(&post), cx);
                if !read {
                    view.read(cx);
                }
                view.linger(window, cx);
                if talk.takes_back {
                    let text = SharedString::from(text);
                    let undo = move |view: &mut Self,
                                     talk: Rc<Talk>,
                                     window: &mut Window,
                                     cx: &mut Context<Self>| {
                        view.take_back(talk, id.clone(), text.clone(), window, cx);
                    };
                    view.offer("chat.desk.replied", &talk, undo, window, cx);
                } else {
                    let name = [("name", (&*talk.name).into())];
                    toast(cx.text_with("chat.desk.replied", &name), window, cx);
                }
            },
        );
    }
    /// Takes an answer back, to be put right and said again.
    fn take_back(
        &mut self,
        talk: Rc<Talk>,
        id: String,
        text: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = chat::MessageRemoveInput {
            conversation: Some(talk.room.id.clone()),
            message: id,
        };
        let was = talk.clone();
        let unread = talk.waiting.then(|| before(&talk));
        cx.work_in(
            window,
            move |api| {
                api.call::<chat::MessageRemove>(&input)?;
                if let Some(unread) = unread {
                    let _ = unread(&api);
                }
                Ok(())
            },
            move |view, answer: Answer<()>, window, cx| match answer {
                Ok(()) => {
                    view.said = None;
                    view.written = None;
                    view.kept = Some(Kept {
                        room: was.room.id.clone(),
                        text,
                        focus: true,
                    });
                    view.hold(&was.room.id, cx);
                    view.read(cx);
                }
                Err(error) => view.failed(&error, window, cx),
            },
        );
    }

    pub fn mark(&mut self, talk: &Rc<Talk>, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.frame.sample {
            return;
        }
        self.busy = true;
        self.settle(&talk.room.id, None, cx);
        if !self.stays() {
            self.leave(None, window, cx);
        }
        let talk = talk.clone();
        cx.call_in::<chat::ReadMark>(
            window,
            all_of(&talk.room.id),
            move |view, answer, window, cx| {
                view.busy = false;
                match answer {
                    Ok(_) => view.offer("chat.desk.marked", &talk, Self::unmark, window, cx),
                    Err(error) => view.failed(&error, window, cx),
                }
                cx.notify();
            },
        );
    }
    fn unmark(&mut self, talk: Rc<Talk>, window: &mut Window, cx: &mut Context<Self>) {
        let unread = before(&talk);
        cx.work_in(
            window,
            move |api| unread(&api),
            |view, answer, window, cx| match answer {
                Ok(()) => view.read(cx),
                Err(error) => view.failed(&error, window, cx),
            },
        );
    }

    pub fn like(&mut self, talk: &Rc<Talk>, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.frame.sample {
            return;
        }
        self.busy = true;
        if !self.stays() {
            self.hold(&talk.room.id, cx);
            self.said = Some(Said {
                talk: talk.clone(),
                id: talk.last.clone(),
                text: None,
            });
        }
        cx.notify();
        let input = chat::ReactionAddInput {
            conversation: talk.room.id.clone(),
            message: talk.last.clone(),
            emoji: LIKE.to_owned(),
        };
        let (talk, reads) = (talk.clone(), all_of(&talk.room.id));
        cx.work_in(
            window,
            move |api| {
                api.call::<React>(&input)?;
                Ok(api.call::<chat::ReadMark>(&reads).is_ok())
            },
            move |view, answer: Answer<bool>, window, cx| {
                view.busy = false;
                match answer {
                    Ok(read) => {
                        view.settle(&talk.room.id, None, cx);
                        if !read {
                            view.read(cx);
                        }
                        if !view.stays() {
                            view.linger(window, cx);
                        }
                        view.offer("chat.desk.liked", &talk, Self::unlike, window, cx);
                    }
                    Err(error) => {
                        view.leave(None, window, cx);
                        view.failed(&error, window, cx);
                    }
                }
            },
        );
    }
    fn unlike(&mut self, talk: Rc<Talk>, window: &mut Window, cx: &mut Context<Self>) {
        let input = chat::ReactionRemoveInput {
            conversation: talk.room.id.clone(),
            message: talk.last.clone(),
            emoji: LIKE.to_owned(),
        };
        let unread = talk.waiting.then(|| before(&talk));
        cx.work_in(
            window,
            move |api| {
                api.call::<Unreact>(&input)?;
                unread.map_or(Ok(()), |unread| unread(&api))
            },
            |view, answer: Answer<()>, window, cx| match answer {
                Ok(()) => {
                    view.leave(None, window, cx);
                    view.read(cx);
                }
                Err(error) => view.failed(&error, window, cx),
            },
        );
    }
}

fn all_of(room: &str) -> chat::ReadMarkInput {
    chat::ReadMarkInput {
        conversation: room.to_owned(),
        all: Some(true),
        ..Default::default()
    }
}
/// Makes a conversation unread again, from the first message the person had not read. What the server tells there, such
/// as who joined, cannot be marked.
fn before(talk: &Talk) -> impl FnOnce(&ows_client::Api) -> Answer<()> + Send + use<> {
    let mut next = chat::MessageListInput {
        conversation: talk.room.id.clone(),
        after: talk.room.read_position,
        limit: Some(20),
        ..Default::default()
    };
    let last = talk.last.clone();
    move |api| {
        let first = loop {
            let page = api.call::<ListPosts>(&next)?;
            let end = page.messages.last().map(|post| post.position);
            let first = page.messages.into_iter().find(|post| post.is_whole());
            if first.is_some() || !page.newer || end.is_none() {
                break first;
            }
            next.after = end;
        };
        let input = chat::UnreadMarkInput {
            conversation: next.conversation,
            message: first.map_or(last, |post| post.id.clone()),
            ..Default::default()
        };
        api.call::<chat::UnreadMark>(&input).map(|_| ())
    }
}
