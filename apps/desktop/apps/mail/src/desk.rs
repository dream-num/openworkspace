//! The mails that came in, for the desk of the Workbench: the newest unread one first in line, answered and put away
//! where they lie. The page's is `modules/mail/client/InboxWidget.tsx`.

mod answer;
mod draw;
mod letter;
mod sheet;

use crate::{act::Act, known::Message};
use answer::{Field, Try};
use gpui::{
    App, Context, FocusHandle, IntoElement, Render, SharedString, Subscription, Window, prelude::*,
};
use letter::{Letter, Prepared, Read};
use ows_api::mail::{
    MessageMark, MessageMarkInput, MessageMove, MessageMoveInput, MessageSearch,
    MessageSearchInput, ThreadGet, ThreadGetInput,
};
use ows_client::{Api, api::Answer};
use ows_ui::{
    Calls, Loaded, Words,
    desk::{self, Frame, Size, Tile},
    parts::{toast_problem, toast_with},
};
use std::{collections::HashMap, rc::Rc};

const EVENTS: &[&str] = &["mail."];

/// A mail that is being answered. It stays while it is, also when it leaves the list or a newer one comes, and so does
/// the draft the answer began with.
#[derive(Clone)]
struct Writing {
    letter: Rc<Letter>,
    text: Option<String>,
    draft: Option<Prepared>,
}

pub struct Inbox {
    frame: Frame,
    post: Loaded<Vec<Rc<Letter>>>,
    unread: i64,
    busy: Option<&'static str>,
    /// The mail the person turned to.
    front: Option<String>,
    writing: Option<Writing>,
    /// What is typed for each mail, so that turning to another one or a late answer of the server loses none of it.
    typed: HashMap<String, Writing>,
    /// The last try to send for each mail. Without an answer to it, nobody knows whether it went.
    tries: HashMap<String, Try>,
    /// The mails read in full before they are answered: only these say where a reply goes.
    full: HashMap<String, Message>,
    /// Drafts on their way out, which are no longer ready to be sent.
    leaving: Vec<String>,
    /// The conversation of the open mail, and which mail was asked for last.
    thread: Option<(String, Vec<Message>)>,
    asked: Option<String>,
    field: Option<Field>,
    /// The answer that has the keyboard as soon as it is drawn.
    begins: bool,
    focus: FocusHandle,
    _follows: Option<Subscription>,
}

impl Tile for Inbox {
    fn new(frame: Frame, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let again = |view: &mut Self, cx: &mut Context<Self>| view.read(cx);
        let follows = (!frame.sample).then(|| cx.follow(EVENTS, again));
        let mut view = Self {
            frame,
            post: Loaded::Waiting,
            unread: 0,
            busy: None,
            front: None,
            writing: None,
            typed: HashMap::new(),
            tries: HashMap::new(),
            full: HashMap::new(),
            leaving: vec![],
            thread: None,
            asked: None,
            field: None,
            begins: false,
            focus: cx.focus_handle(),
            _follows: follows,
        };
        view.read(cx);
        view
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, _: &mut Context<Self>) {
        self.frame = frame;
    }
    fn is_empty(&self) -> bool {
        self.writing.is_none() && self.post.ready().is_some_and(Vec::is_empty)
    }
    fn headline(&self, cx: &App) -> Option<SharedString> {
        let count = [("count", self.unread.into())];
        (self.unread > 0).then(|| cx.text_with("mail.desk.headline", &count))
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

/// Reading.
impl Inbox {
    fn read(&mut self, cx: &mut Context<Self>) {
        if self.frame.sample {
            (self.post, self.unread) = (Loaded::Ready(letter::samples(cx)), 2);
            return;
        }
        self.asked = None;
        cx.work(
            |api| letter::read(&api),
            |view, answer: Answer<Read>, cx| {
                match answer {
                    Ok(read) => {
                        view.unread = read.unread;
                        view.post = Loaded::Ready(letter::letters(read.mails, cx));
                    }
                    Err(error) => view.post.take(Err(error)),
                }
                cx.notify();
            },
        );
        cx.notify();
    }
    fn letters(&self) -> &[Rc<Letter>] {
        self.post.ready().map_or(&[], Vec::as_slice)
    }
    /// The newest unread one, else the newest.
    fn first(&self) -> Option<Rc<Letter>> {
        let letters = self.letters();
        let unread = letters.iter().find(|letter| letter.unread);
        let written = || self.writing.as_ref().map(|writing| writing.letter.clone());
        unread.or(letters.first()).cloned().or_else(written)
    }
    /// The one that is open: what is being answered, else what the person turned to, else the first.
    fn open(&self) -> Option<Rc<Letter>> {
        let written = self.writing.as_ref().map(|writing| &writing.letter);
        let key = written.map(|letter| &letter.key).or(self.front.as_ref());
        let here = key.and_then(|key| self.letters().iter().find(|letter| letter.key == *key));
        here.or(written).cloned().or_else(|| self.first())
    }
    /// The unread ones first, for where only a few have room.
    fn in_line(&self) -> Vec<Rc<Letter>> {
        let mut letters = self.letters().to_vec();
        letters.sort_by_key(|letter| std::cmp::Reverse((letter.unread, letter.at)));
        letters
    }
    /// Reads the conversation of the open mail, where it is not read yet.
    fn look_at(&mut self, letter: &Letter, cx: &mut Context<Self>) {
        if self.asked.as_ref() == Some(&letter.key) {
            return;
        }
        let Some(mailbox) = &letter.mailbox else {
            return;
        };
        self.asked = Some(letter.key.clone());
        let (key, input) = (letter.key.clone(), thread_of(&mailbox.address, &letter.id));
        cx.call::<ThreadGet>(input, move |view, answer, cx| {
            if let Ok(thread) = answer
                && view.asked.as_ref() == Some(&key)
            {
                view.thread = Some((key, thread.messages));
                cx.notify();
            }
        });
    }
    /// The open mail in full, and what was begun to answer it.
    fn sheet(&self, letter: &Letter) -> (Option<&Message>, Option<Prepared>) {
        let thread = self.thread.as_ref().filter(|(key, _)| *key == letter.key);
        let Some((_, messages)) = thread else {
            return (None, None);
        };
        let mail = messages.iter().find(|message| message.id == letter.id);
        let ready =
            |message: &&Message| message.draft == Some(true) && !self.leaving.contains(&message.id);
        let draft = messages.iter().rev().find(ready).map(Prepared::of);
        (mail, draft)
    }
}
fn thread_of(mailbox: &str, message: &str) -> ThreadGetInput {
    ThreadGetInput {
        mailbox: mailbox.to_owned(),
        message: message.to_owned(),
        ..Default::default()
    }
}

/// What the person does with a mail.
impl Inbox {
    /// Shows a change first, and takes it back when the mail server does not agree.
    fn act(
        &mut self,
        letter: &Rc<Letter>,
        text: &str,
        work: impl FnOnce(&Api) -> Answer<()> + Send + 'static,
        undo: impl Fn(&Api) -> Answer<()> + Clone + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = Some("act");
        cx.notify();
        let said = cx.text_with(text, &[("subject", (&*letter.subject).into())]);
        cx.work_in(
            window,
            move |api| work(&api),
            move |view, answer, window, cx| {
                view.busy = None;
                cx.notify();
                if let Err(error) = answer {
                    toast_problem(&error, window, cx);
                    return view.read(cx);
                }
                let this = cx.weak_entity();
                let undo = move |window: &mut Window, cx: &mut App| {
                    let undo = undo.clone();
                    let _ = this.update(cx, |_, cx| {
                        cx.work_in(
                            window,
                            move |api| undo(&api),
                            |view, answer, window, cx| {
                                if let Err(error) = answer {
                                    toast_problem(&error, window, cx);
                                }
                                view.read(cx);
                            },
                        );
                    });
                };
                toast_with(said, cx.text("ui.undo"), undo, window, cx);
            },
        );
    }

    fn archive(&mut self, letter: &Rc<Letter>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mailbox) = letter.mailbox.clone().filter(|_| self.busy.is_none()) else {
            return;
        };
        if let Some(letters) = self.post.ready_mut() {
            letters.retain(|each| each.key != letter.key);
        }
        self.unread = (self.unread - i64::from(letter.unread)).max(0);
        let input = moved(&mailbox.address, &letter.id, "archive");
        let work = move |api: &Api| api.call::<MessageMove>(&input).map(|_| ());
        let (address, was) = (
            mailbox.address.clone(),
            (letter.id.clone(), letter.sent.clone()),
        );
        let subject = letter.subject.to_string();
        // On many servers a mail gets another id where it is moved to. The one it was sent with stays, and finds it
        // there.
        let undo = move |api: &Api| {
            let (id, sent) = &was;
            let found = sent.as_ref().and_then(|sent| {
                let input = MessageSearchInput {
                    mailbox: address.clone(),
                    folder: Some("all".into()),
                    subject: Some(subject.clone()),
                    limit: Some(50),
                    position: Some(0),
                    ..Default::default()
                };
                let page = api.call::<MessageSearch>(&input).ok()?;
                let mut mails = page.messages.into_iter();
                Some(
                    mails
                        .find(|mail| mail.message_id.as_ref() == Some(sent))?
                        .id,
                )
            });
            let input = moved(&address, found.as_ref().unwrap_or(id), "inbox");
            api.call::<MessageMove>(&input).map(|_| ())
        };
        self.act(letter, "mail.desk.archived", work, undo, window, cx);
    }

    fn mark(&mut self, letter: &Rc<Letter>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mailbox) = letter.mailbox.clone().filter(|_| self.busy.is_none()) else {
            return;
        };
        self.seen(&letter.key, false);
        self.front = Some(letter.key.clone());
        let read = marked(&mailbox.address, &letter.id, true);
        let work = move |api: &Api| api.call::<MessageMark>(&read).map(|_| ());
        let unread = marked(&mailbox.address, &letter.id, false);
        let undo = move |api: &Api| api.call::<MessageMark>(&unread).map(|_| ());
        self.act(letter, "mail.desk.marked", work, undo, window, cx);
    }
    /// The mail is unread, or is not any more.
    fn seen(&mut self, key: &str, unread: bool) {
        let letters = self.post.ready_mut().into_iter().flatten();
        for letter in letters.filter(|letter| letter.key == key) {
            Rc::make_mut(letter).unread = unread;
        }
        self.unread = (self.unread + if unread { 1 } else { -1 }).max(0);
    }
    fn turn_to(&mut self, key: &str, cx: &mut Context<Self>) {
        self.front = Some(key.to_owned());
        self.writing = self.typed.get(key).cloned();
        self.begins = self.writing.is_some();
        cx.notify();
    }
}
fn moved(mailbox: &str, message: &str, to: &str) -> MessageMoveInput {
    MessageMoveInput {
        mailbox: mailbox.to_owned(),
        messages: vec![message.to_owned()],
        to: to.to_owned(),
    }
}
fn marked(mailbox: &str, message: &str, seen: bool) -> MessageMarkInput {
    MessageMarkInput {
        mailbox: mailbox.to_owned(),
        messages: vec![message.to_owned()],
        seen,
    }
}

impl Render for Inbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tints = self.frame.tints(cx);
        if let Loaded::Failed(_) = self.post {
            let retry = cx.listener(|view, _, _, cx| {
                view.post = Loaded::Waiting;
                view.read(cx);
            });
            return desk::problem(&self.frame, retry, cx).into_any_element();
        }
        let body = desk::body(&self.frame, &tints, false);
        if self.post.ready().is_none() {
            return body.child(desk::waits(cx)).into_any_element();
        }
        if self.frame.sample {
            // The language can change while the dialog is open.
            self.post = Loaded::Ready(letter::samples(cx));
        }
        let (Some(first), Some(open)) = (self.first(), self.open()) else {
            let none = desk::empty(cx.text("mail.desk.none"), None, None, &self.frame, &tints);
            return body.child(none).into_any_element();
        };
        let shown = match self.frame.size {
            Size::Icon => self.icon(&first, cx),
            Size::Small if self.writing.is_some() => self.reply_alone(&open, window, cx),
            Size::Small => self.small(&first, window, cx),
            Size::Medium => self.cards(window, cx),
            Size::Large | Size::Xlarge => self.beside(&open, window, cx),
        };
        body.track_focus(&self.focus)
            .child(shown)
            .into_any_element()
    }
}
/// The acts of a mail here, with their names for the tour, their icons, and their texts: the short one, and the one
/// that says what of.
const ACTS: [(Act, &str, &str, &str, &str); 2] = [
    (
        Act::Archive,
        "mail-desk-archive",
        "archive",
        "mail.web.archive",
        "mail.desk.archive",
    ),
    (
        Act::Read,
        "mail-desk-read",
        "drafts",
        "mail.files.markRead",
        "mail.desk.read",
    ),
];
