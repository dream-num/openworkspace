//! The conversation that is open: its messages one under the other, and what can be done with all of it.

pub mod cited;
pub mod delivery;
mod evidence;
pub mod files;
mod invite;
pub mod letter;
mod message;
mod paragraphs;

use crate::known::{Mailbox, Message, Thread};
use crate::{
    ALL, Mail, View, act::Act, cache, compose::Start, help::Help, list, pages::Key, side::able,
};
use cited::Cited;
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, Render, ScrollHandle,
    SharedString, Subscription, WeakEntity, Window, div, prelude::*, px,
};
use gpui_component::{Disableable, menu::DropdownMenu, scroll::ScrollableElement};
use letter::{Letter, Over, Stands};
use ows_api::mail::{
    DeliveryGet, DeliveryGetInput, DeliveryGetOutput, MessageMark, MessageMarkInput,
    StatusGetOutput, ThreadGet, ThreadGetInput,
};
use ows_ui::{
    Answer, Calls, Loaded, Named, Paints, Sides, Words, apart,
    parts::{button, column, failed, glyph, icon_button, measured, quiet, row, waiting_rows},
};
use std::collections::{HashMap, HashSet};

/// Where a conversation begins and ends, and how far its words stand in from there: beside the picture of who wrote.
const EDGE: f32 = 16.;
const INSET: f32 = FACE + 16.;
/// How large that picture is.
const FACE: f32 = 40.;
/// How high the bar over the conversation is, which goes on with the one over the list.
const BAR: f32 = 48.;
/// In less room the words begin where the pictures do.
const SLIM: f32 = 520.;

/// Why something is not offered, as far as the mailbox says so. None where it is.
type Off = Option<Option<String>>;
#[derive(Default)]
struct Allowed {
    acts: Vec<(Act, Off)>,
    /// None where the labels are not known, as over several mailboxes.
    labels: Option<Off>,
    /// Kept for somebody who left: it is only read.
    retained: bool,
}

pub struct Reading {
    mail: WeakEntity<Mail>,
    mailbox: String,
    /// The message that was opened: the conversation is the one it is in.
    message: String,
    thread: Loaded<Thread>,
    recent: Option<letter::Recent>,
    turn: usize,
    letters: HashMap<String, (Entity<Letter>, [Subscription; 2])>,
    /// What became of the messages the person sent. One that could not be read says why.
    delivery: HashMap<String, Answer<DeliveryGetOutput>>,
    invites: HashMap<String, invite::Answered>,
    /// Marked as read already, or left unread by the reader.
    marked: HashSet<String>,
    /// Where the link under the mouse leads.
    over: Option<SharedString>,
    help: Option<Entity<Help>>,
    scroll: ScrollHandle,
    /// The paragraph of that message that the link named.
    cited: Option<Cited>,
    /// Whether a link led to one of the messages, which then comes into view. Out of the list it opens at its top.
    seeks: bool,
    slim: bool,
}

impl Reading {
    pub(crate) fn new(
        mail: WeakEntity<Mail>,
        (mailbox, message): Key,
        recent: Option<letter::Recent>,
        cited: Option<Cited>,
        status: Option<StatusGetOutput>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let helps = status.as_ref().and_then(|status| status.assistant.as_ref());
        let help = helps
            .is_some_and(|assistant| assistant.state == "ready")
            .then(|| {
                let (reading, mailbox) = (cx.entity().downgrade(), mailbox.clone());
                cx.new(|_| Help::new(reading, mailbox))
            });
        let mut this = Self {
            mail,
            mailbox,
            message,
            thread: Loaded::Waiting,
            recent,
            turn: 0,
            letters: HashMap::new(),
            delivery: HashMap::new(),
            invites: HashMap::new(),
            marked: HashSet::new(),
            over: None,
            help,
            scroll: ScrollHandle::new(),
            cited,
            seeks: false,
            slim: false,
        };
        this.resolve(cx);
        this.read(cx);
        this
    }

    /// Brings the message that it was opened at into view, once it is there.
    pub(crate) fn seek(&mut self) {
        self.seeks = true;
    }
    pub(crate) fn mail(&self) -> WeakEntity<Mail> {
        self.mail.clone()
    }
    pub fn mailbox(&self) -> &str {
        &self.mailbox
    }
    pub fn thread(&self) -> Option<&Thread> {
        self.thread.ready()
    }
    /// Whether the conversation holds a message.
    pub fn holds(&self, key: &Key) -> bool {
        key.0 == self.mailbox
            && (key.1 == self.message || self.messages().iter().any(|message| message.id == key.1))
    }
    /// Whether it was opened at this message: its line in the list is the one that stands out, and not those of the
    /// whole conversation.
    pub fn is_of(&self, key: &Key) -> bool {
        key.0 == self.mailbox && key.1 == self.message
    }
    fn messages(&self) -> &[Message] {
        self.thread.ready().map_or(&[], |thread| &thread.messages)
    }
    fn keys(&self) -> Vec<Key> {
        let ids = self.messages().iter().map(|message| message.id.clone());
        ids.map(|id| (self.mailbox.clone(), id)).collect()
    }

    pub(crate) fn read(&mut self, cx: &mut Context<Self>) {
        if self.cited.as_ref().is_some_and(Cited::covers) {
            return;
        }
        let input = ThreadGetInput {
            mailbox: self.mailbox.clone(),
            message: self.message.clone(),
            ..Default::default()
        };
        self.turn += 1;
        let turn = self.turn;
        if let Some(recent) = &self.recent
            && self.cited.is_none()
        {
            let name = format!("{} {}", recent.scope, self.message);
            cx.read_delta::<ThreadGet>(
                name,
                input,
                cache::keep_thread,
                cache::thread,
                move |this, local, answer, cx| {
                    if this.turn != turn || (local && this.thread.ready().is_some()) {
                        return;
                    }
                    if let Err(error) = &answer {
                        if error.passes() && this.thread.ready().is_some() {
                            return;
                        }
                        this.thread = Loaded::Failed(error.clone());
                        this.letters.clear();
                        cx.notify();
                        return;
                    }
                    this.thread.take(answer);
                    this.took(local, cx);
                },
            );
            return;
        }
        let name = format!("{} {}", self.mailbox, self.message);
        cx.read::<ThreadGet>(&name, input, |this, answer, cx| {
            this.thread.take(answer);
            this.took(false, cx);
        });
    }

    /// Opens what came, and tells the server what is read now.
    fn took(&mut self, local: bool, cx: &mut Context<Self>) {
        let messages = self.messages().to_vec();
        for message in &messages {
            let known = self.letters.get(&message.id);
            if !known.is_some_and(|(letter, _)| letter.read(cx).is_of(message)) {
                let recent = if self.cited.is_none() && message.draft != Some(true) {
                    self.recent.clone()
                } else {
                    None
                };
                let letter = cx.new(|cx| Letter::of(&self.mailbox, message, recent, cx));
                let over = cx.subscribe(&letter, |this: &mut Self, _, over: &Over, cx| {
                    this.over = over.0.clone();
                    cx.notify();
                });
                let stands = cx.subscribe(&letter, |this: &mut Self, _, stands: &Stands, cx| {
                    this.center(stands.0, cx);
                });
                self.letters
                    .insert(message.id.clone(), (letter, [over, stands]));
            }
            let sent = message.folders.iter().any(|folder| folder == "sent");
            if !local && sent && message.draft != Some(true) {
                self.read_delivery(message.id.clone(), cx);
            }
        }
        self.mark_cited(cx);
        if !local {
            self.mark_read(&messages, cx);
        }
        cx.notify();
    }

    fn mark_read(&mut self, messages: &[Message], cx: &mut Context<Self>) {
        let foreign = self.of_mailbox(cx, |mailbox| {
            mailbox.provider == "native" && mailbox.kind == "delegated"
        });
        let unread = messages
            .iter()
            .filter(|message| message.unread && message.draft != Some(true));
        let unread: Vec<_> = unread
            .map(|message| message.id.clone())
            .filter(|id| !self.marked.contains(id))
            .collect();
        if unread.is_empty() || foreign != Some(false) {
            return;
        }
        self.marked.extend(unread.iter().cloned());
        let input = MessageMarkInput {
            mailbox: self.mailbox.clone(),
            messages: unread,
            seen: true,
        };
        cx.call::<MessageMark>(input, |this, answer, cx| {
            if answer.is_ok() {
                this.refresh_all(cx);
            }
        });
    }
    /// Lets the whole of Mail read again, which reads this conversation too: that waits until it is done here.
    fn refresh_all(&self, cx: &mut Context<Self>) {
        let mail = self.mail.clone();
        cx.defer(move |cx| {
            let _ = mail.update(cx, |mail, cx| mail.refresh(cx));
        });
    }
    fn of_mailbox<T>(&self, cx: &gpui::App, ask: impl Fn(&Mailbox) -> T) -> Option<T> {
        let mail = self.mail.upgrade()?;
        mail.read(cx).mailbox_of(&self.mailbox).map(ask)
    }

    /// Whether its mailbox may write.
    pub(crate) fn sends(&self, cx: &App) -> bool {
        self.of_mailbox(cx, |mailbox| mailbox.rights.send_as == Some(true)) == Some(true)
    }

    fn read_delivery(&mut self, id: String, cx: &mut Context<Self>) {
        let input = DeliveryGetInput {
            mailbox: self.mailbox.clone(),
            message: id.clone(),
        };
        cx.call::<DeliveryGet>(input, move |this, answer, _| {
            this.delivery.insert(id, answer);
        });
    }

    /// Writes an answer, or sends the message on.
    pub(crate) fn answer(&self, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        let mailbox = self.mailbox.clone();
        let _ = self.mail.update(cx, |mail, cx| {
            mail.compose(start, Some(mailbox), window, cx);
        });
    }

    fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let mut keys = self.keys();
        if act == Act::Unread {
            // The conversation waits again when its last message does.
            keys = keys.pop().into_iter().collect();
            self.marked.extend(keys.iter().map(|key| key.1.clone()));
        }
        let mail = self.mail.clone();
        // The mail may take this conversation away: that waits until it is done here.
        window.defer(cx, move |window, cx| {
            let _ = mail.update(cx, |mail, cx| {
                mail.act(keys, act, window, cx);
                if act == Act::Unread {
                    mail.close_reading(window, cx);
                }
            });
        });
    }

    /// What its mailbox lets be done with the conversation, as the page offers it.
    fn allowed(&self, mail: &Mail) -> Allowed {
        let Some(mailbox) = mail.mailbox_of(&self.mailbox) else {
            return Allowed::default();
        };
        let place = self.place();
        let away = matches!(place, View::Trash | View::Spam);
        let (archive, trash) = (able(mailbox, "archive").err(), able(mailbox, "trash").err());
        let back = trash.clone().and(archive.clone());
        let mut acts = vec![
            (Act::Archive, place == View::Inbox, archive),
            (Act::Spam, !away, None),
            (Act::Trash, place != View::Trash, trash),
            (Act::Inbox, place != View::Inbox, back),
        ];
        acts.retain(|(_, stands, _)| *stands);
        Allowed {
            acts: acts.into_iter().map(|(act, _, off)| (act, off)).collect(),
            labels: (mail.mailbox != ALL).then(|| able(mailbox, "labels").err()),
            retained: mailbox.provider == "native" && mailbox.kind == "delegated",
        }
    }
    /// The buttons for that at the left of the bar, and the one that leaves the conversation unread at its right.
    fn tools(&self, allowed: Allowed, cx: &mut Context<Self>) -> (Vec<AnyElement>, AnyElement) {
        let mut out = vec![];
        for (act, off) in allowed.acts {
            out.push(self.draw_act(act, off, cx));
        }
        out.extend(allowed.labels.and_then(|off| self.draw_labels(off, cx)));
        let retained = allowed.retained;
        let retained = retained.then(|| Some(cx.text("mail.web.retained").to_string()));
        (out, self.draw_act(Act::Unread, retained, cx))
    }
    fn draw_act(&self, act: Act, off: Off, cx: &mut Context<Self>) -> AnyElement {
        let (name, icon, text) = act.looks();
        let why = off.clone().flatten().map(SharedString::from);
        icon_button(name, icon, why.unwrap_or_else(|| cx.text(text)))
            .disabled(off.is_some())
            .on_click(cx.listener(move |this, _, window, cx| this.act(act, window, cx)))
            .named(format!("open {name}"))
            .into_any_element()
    }
    fn draw_labels(&self, off: Off, cx: &App) -> Option<AnyElement> {
        let place = div().relative().named("open label");
        if let Some(why) = off {
            let why = why.map_or(cx.text("mail.label.labels"), SharedString::from);
            let button = icon_button("label", "label", why).disabled(true);
            return Some(place.child(button).into_any_element());
        }
        let messages: Vec<_> = self.messages().iter().map(|one| one.id.clone()).collect();
        let carried = self.messages().iter();
        let carried: Vec<_> = carried
            .map(|one| one.labels.clone().unwrap_or_default())
            .collect();
        let mail = self.mail.upgrade()?;
        let button = icon_button("label", "label", cx.text("mail.label.labels")).dropdown_menu(
            move |menu, _, cx| Mail::label_menu(&mail, messages.clone(), carried.clone(), menu, cx),
        );
        Some(place.child(button).into_any_element())
    }

    fn draw_tools(&self, cx: &mut Context<Self>) -> Div {
        let mail = self.mail.upgrade();
        let allowed = mail.map(|mail| self.allowed(mail.read(cx)));
        let (acts, unread) = self.tools(allowed.unwrap_or_default(), cx);
        // Nothing is done with a mail that is not shown.
        let covered = self.cited.as_ref().is_some_and(Cited::covers);
        row()
            .flex_none()
            .h(px(BAR))
            .px(px(EDGE + 6.))
            .gap(px(8.))
            .child(
                icon_button("back", "arrow_back", cx.text("mail.web.back"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let mail = this.mail.clone();
                        window.defer(cx, move |window, cx| {
                            let _ = mail.update(cx, |mail, cx| mail.close_reading(window, cx));
                        });
                    }))
                    .named("to-list"),
            )
            .children((!covered).then_some(acts).into_iter().flatten())
            .child(div().flex_1())
            .children((!covered).then_some(unread))
    }
    /// The same in the bar of a window of its own.
    pub fn window_head(&self, mail: &Mail, cx: &mut Context<Self>) -> AnyElement {
        let (acts, unread) = self.tools(self.allowed(mail), cx);
        apart::bar(cx)
            .child(
                row()
                    .flex_1()
                    .child(row().occlude().gap(px(8.)).children(acts)),
            )
            .child(row().occlude().pe(px(8.)).child(unread))
            .into_any_element()
    }
    /// Whether the conversation has a window of its own.
    fn is_apart(&self, cx: &App) -> bool {
        let mail = self.mail.upgrade();
        mail.is_some_and(|mail| mail.read(cx).from.is_some())
    }

    /// Where the conversation is, for what can be done with it: a search and a label hold messages of all folders.
    fn place(&self) -> View {
        let messages = self.messages();
        let within = |folder: &str| {
            messages
                .iter()
                .all(|one| one.folders.contains(&folder.into()))
        };
        if messages.is_empty() {
            View::Inbox
        } else if within("trash") {
            View::Trash
        } else if within("spam") {
            View::Spam
        } else if messages
            .iter()
            .any(|one| one.folders.contains(&"inbox".into()))
        {
            View::Inbox
        } else {
            View::All
        }
    }

    fn draw_subject(&self, thread: &Thread, cx: &App) -> Div {
        div()
            .relative()
            .flex_none()
            .pt(px(4.))
            .pb(px(16.))
            .ps(px(self.inset()))
            .pe(px(EDGE))
            .text_size(px(22.))
            .line_height(px(28.))
            .child(list::subject(&thread.subject, cx))
            .named("subject")
    }
    /// Where the words begin: beside the pictures, or under them where there is little room.
    pub(crate) fn inset(&self) -> f32 {
        if self.slim { EDGE } else { EDGE + INSET }
    }
}

/// Scrolls until a message is at the top, or as far as a message begins there: none is seen from its middle.
fn begin_with(scroll: &ScrollHandle, first: usize) {
    let top = scroll.bounds().top();
    let most = scroll.max_offset().y;
    let tops = (0..=first).filter_map(|at| scroll.bounds_for_item(at));
    let mut tops = tops.map(|bounds| bounds.top() - top);
    let to = tops.rfind(|top| *top <= most).unwrap_or_default();
    scroll.set_offset(gpui::point(px(0.), -to));
}

impl Render for Reading {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let covered = self.cited.as_ref().is_some_and(Cited::covers);
        let cited = self.draw_cited(cx);
        let inside: AnyElement = match &self.thread {
            // What is said over it is all there is.
            _ if covered && cited.is_some() => div().into_any_element(),
            Loaded::Waiting => waiting_rows(6).into_any_element(),
            Loaded::Failed(error) => {
                failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx).into_any_element()
            }
            Loaded::Ready(thread) => {
                let messages: Vec<_> = thread
                    .messages
                    .iter()
                    .enumerate()
                    .map(|(at, message)| self.draw_message(at, message, cx))
                    .collect();
                let help = self.help.clone();
                let before = 1 + usize::from(help.is_some());
                let at = thread
                    .messages
                    .iter()
                    .position(|one| one.id == self.message);
                if std::mem::take(&mut self.seeks)
                    && let Some(at) = at.filter(|at| *at > 0)
                {
                    let scroll = self.scroll.clone();
                    // Where each message stands is known as soon as this was drawn.
                    window.defer(cx, move |window, _| {
                        begin_with(&scroll, before + at);
                        window.refresh();
                    });
                }
                column()
                    .id("conversation")
                    .size_full()
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .child(self.draw_subject(thread, cx))
                    .children(help)
                    .children(messages)
                    .children(self.draw_answers(thread, cx))
                    // Room for what is said at the bottom of the window.
                    .child(div().flex_none().h(px(88.)))
                    .into_any_element()
            }
        };
        column()
            .relative()
            .size_full()
            .bg(paint.surface)
            .child(measured(
                |this: &mut Self, room, cx| {
                    let slim = room.width < px(SLIM);
                    if this.slim != slim {
                        this.slim = slim;
                        cx.notify();
                    }
                },
                cx,
            ))
            .children((!self.is_apart(cx)).then(|| self.draw_tools(cx)))
            // Not over the subject, which is out of sight where the paragraph is in view.
            .children(cited)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(inside)
                    .vertical_scrollbar(&self.scroll),
            )
            .children(self.over.as_ref().map(|link| letter::draw_over(link, cx)))
    }
}

/// Reply controls outlive the draw pass. Only copy the body when the person uses one.
enum Response {
    Reply { all: bool, to: Option<String> },
    Forward,
}

impl Reading {
    fn compose_response(
        &mut self,
        response: &Response,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(last) = self
            .messages()
            .iter()
            .rev()
            .find(|one| one.draft != Some(true))
        else {
            return;
        };
        let message = Box::new(last.clone());
        let start = match response {
            Response::Reply { all, to } => Start::Reply {
                message,
                all: *all,
                to: to.clone(),
                text: None,
            },
            Response::Forward => Start::Forward(message),
        };
        self.answer(start, window, cx);
    }

    /// The buttons under the last message. A message to a group can be answered to the group or to who wrote it.
    fn answers(
        &self,
        thread: &Thread,
        cx: &App,
    ) -> Option<Vec<(String, &'static str, SharedString, Response)>> {
        let last = thread
            .messages
            .iter()
            .rev()
            .find(|one| one.draft != Some(true))?;
        let groups = last.group_addresses.as_deref().unwrap_or_default();
        let mut answers: Vec<(String, &str, SharedString, Response)> = vec![];
        let reply = |to: Option<&String>| Response::Reply {
            all: false,
            to: to.cloned(),
        };
        if !groups.is_empty() && last.from != self.mailbox && !groups.contains(&last.from) {
            let text = cx.text("mail.routing.replySender");
            answers.push((
                "reply-sender".into(),
                "reply",
                text,
                reply(Some(&last.from)),
            ));
        }
        for group in groups {
            let text = cx.text("mail.routing.replyGroup");
            let text = if groups.len() > 1 {
                format!("{text} \u{b7} {group}").into()
            } else {
                text
            };
            answers.push((
                format!("reply-group {group}"),
                "reply",
                text,
                reply(Some(group)),
            ));
        }
        let mut others = last.reply_to.iter().flatten();
        if groups.is_empty() || others.any(|to| !groups.contains(to) && *to != last.from) {
            answers.push((
                "reply".into(),
                "reply",
                cx.text("mail.web.reply"),
                reply(None),
            ));
        }
        let all = Response::Reply {
            all: true,
            to: None,
        };
        answers.push((
            "reply-all".into(),
            "reply",
            cx.text("mail.web.replyAll"),
            all,
        ));
        let forward = Response::Forward;
        answers.push((
            "forward".into(),
            "reply-mirrored",
            cx.text("mail.web.forward"),
            forward,
        ));
        Some(answers)
    }

    pub(crate) fn shortcut(
        &mut self,
        key: ows_ui::shortcuts::Key,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use ows_ui::shortcuts::Key;
        if key == Key::Archive {
            let Some(mail) = self.mail.upgrade() else {
                return;
            };
            let allowed = self.allowed(mail.read(cx));
            if allowed.acts.contains(&(Act::Archive, None)) {
                self.act(Act::Archive, window, cx);
            }
            return;
        }
        if !self.sends(cx) {
            return;
        }
        let Some(answers) = self.thread().and_then(|thread| self.answers(thread, cx)) else {
            return;
        };
        let target = match key {
            Key::ReplyAll => "reply-all",
            Key::PassOn => "forward",
            _ => "reply",
        };
        if let Some((_, _, _, response)) = answers
            .into_iter()
            .find(|(name, ..)| name == target || (target == "reply" && name == "reply-sender"))
        {
            self.compose_response(&response, window, cx);
        }
    }

    fn draw_answers(&self, thread: &Thread, cx: &mut Context<Self>) -> Option<Div> {
        let sends = self.sends(cx);
        let answers = self.answers(thread, cx)?;
        let buttons = answers.into_iter().map(|(name, icon, text, response)| {
            button(SharedString::from(name.clone()))
                .icon(glyph(icon).size(px(20.)))
                .label(text)
                .disabled(!sends)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.compose_response(&response, window, cx);
                }))
                .named(name)
        });
        let buttons: Vec<_> = buttons.collect();
        let why = (!sends).then(|| quiet(cx.text("mail.web.readOnly"), cx).named("read-only"));
        Some(
            column()
                .relative()
                .gap(px(4.))
                .ps(px(self.inset()))
                .pe(px(EDGE))
                .pt(px(16.))
                .child(row().flex_wrap().gap(px(8.)).children(buttons))
                .children(why),
        )
    }
}
