//! The conversations of a group, what happened last first. Home has all of them with the threads in them, and what
//! waits for the person above.

use crate::{
    book::Book,
    faces::room_face,
    marks,
    menus::{MenuAt, trigger},
    place::RoomPlace,
    rows::{FACE, Row, over, placed},
    secretary,
    side::{Dragged, Shown},
    wire::{ListThreads, Post, Room},
};
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, ListAlignment, ListState,
    MouseButton, MouseDownEvent, ParentElement, Render, SharedString, Styled, Subscription, Window,
    div, list, prelude::*, px,
};
use gpui_component::{Sizable, button::ButtonVariants};
use ows_api::{chat, copilot};
use ows_ui::{
    Calls, Loaded, Named, Paints, Route, Sides, When, Words, Workspace, beside, enter, open,
    parts::{
        Worded, column, empty, failed, icon_button, quiet, row, signed, small_button, symbol,
        toast_problem, waiting,
    },
    people::{Face, agent},
    pieces,
    tip::Tip,
};
use std::collections::{HashMap, HashSet};

/// A conversation, or one of its threads.
#[derive(Clone)]
struct Entry {
    room: Room,
    thread: Option<Post>,
    at: i64,
}
enum Line {
    Heading(SharedString),
    Invitation(Box<chat::invitation_list::Invitation>),
    /// The person's own agent.
    Agent(Box<copilot::agent_get::Agent>),
    Entry(Box<Entry>),
}

/// What was done with a conversation of the list, for the chat to go on with.
pub enum Did {
    /// Its menu was asked for.
    Asked { room: String, at: MenuAt },
    /// It was pressed, which leads to it.
    Chosen { room: String, route: Route },
    /// Its threads were asked for.
    Threads(String),
    /// It is dragged.
    Held,
}
impl gpui::EventEmitter<Did> for Home {}

pub struct Home {
    book: Entity<Book>,
    /// The section whose conversations are shown. None is Home, with all of them.
    of: Option<String>,
    /// The threads of each conversation, with what they were read for.
    threads: HashMap<String, (Moment, Vec<Post>)>,
    /// The lists that show only what is unread.
    unread: HashSet<Option<String>>,
    only_threads: bool,
    /// The conversation with the person's own agent is open.
    pub with_agent: bool,
    /// The one that is open, and its thread.
    pub open: Option<(String, Option<String>)>,
    lines: Vec<Line>,
    list: ListState,
    _follows: Option<Subscription>,
}
/// What tells whether threads have to be read again.
type Moment = (i64, i64, i64);
fn moment(room: &Room) -> Moment {
    (
        room.last_at(),
        room.thread_unread,
        room.read_position.unwrap_or(0),
    )
}
/// Something about a conversation that a small sign beside its name says, in words for whoever asks.
fn sign(id: &str, icon: &str, why: &str, cx: &App) -> AnyElement {
    let why = cx.text(why);
    div()
        .id(SharedString::from(format!("{icon} {id}")))
        .flex_none()
        .text_color(cx.paint().on_surface_variant)
        .child(symbol(icon).size(px(14.)))
        .tip(why)
        .into_any_element()
}

impl Home {
    /// `shows` is whether the list is ever seen: a conversation in a window of its own has none beside it.
    pub fn new(book: Entity<Book>, shows: bool, cx: &mut Context<Self>) -> Self {
        let follows = shows.then(|| cx.observe(&book, |this, _, cx| this.follow(cx)));
        let mut this = Self {
            book,
            of: None,
            threads: HashMap::new(),
            unread: HashSet::new(),
            only_threads: false,
            with_agent: false,
            open: None,
            lines: vec![],
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            _follows: follows,
        };
        if shows {
            this.follow(cx);
        }
        this
    }

    /// Shows another section, or all conversations.
    pub fn turn(&mut self, of: Option<String>, cx: &mut Context<Self>) {
        if self.of != of {
            self.of = of;
            self.only_threads = false;
            self.lines.clear();
            self.list.reset(0);
        }
        self.arrange(cx);
    }
    /// Shows the threads alone, or the conversations with them.
    pub fn show_threads(&mut self, alone: bool, cx: &mut Context<Self>) {
        self.only_threads = alone;
        self.arrange(cx);
    }
    /// Reads the threads of the conversations something happened in.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let rooms = self.book.read(cx).all().iter();
        let stale = rooms
            .filter(|room| room.has_threads == Some(true))
            .filter(|room| {
                let known = self.threads.get(&room.id);
                known.is_none_or(|(at, _)| *at != moment(room))
            });
        let stale: Vec<_> = stale
            .map(|room| (room.id.clone(), room.muted(), moment(room)))
            .collect();
        for (id, muted, at) in stale {
            self.threads.entry(id.clone()).or_default().0 = at;
            let input = chat::ThreadListInput {
                conversation: Some(id.clone()),
                followed_only: Some(muted),
                include_latest_reply: Some(true),
                limit: Some(100),
                ..Default::default()
            };
            cx.call::<ListThreads>(input, move |this, threads, cx| {
                if let Ok(threads) = threads {
                    this.threads.insert(id, (at, threads));
                    this.arrange(cx);
                }
            });
        }
        self.arrange(cx);
    }

    pub fn arrange(&mut self, cx: &mut Context<Self>) {
        let unread = self.unread.contains(&self.of);
        let book = self.book.read(cx);
        let mut entries: Vec<Entry> = vec![];
        for room in book.all() {
            let whole = self.of.is_none();
            if self
                .of
                .as_ref()
                .is_some_and(|of| book.place_of(&room.id) != *of)
            {
                continue;
            }
            let threads = self
                .threads
                .get(&room.id)
                .map(|(_, threads)| threads.as_slice());
            let threads = threads.unwrap_or_default();
            // Home leaves out what the person ignores. In its section it is found.
            let new = room.mentions > 0 || (!room.muted() && room.is_unread());
            let new = if whole { room.unread > 0 } else { new };
            if (!whole || !room.muted()) && !self.only_threads && (!unread || new) {
                let mut room = room.clone();
                if whole {
                    // Mentions in replies belong to the rows of their threads.
                    let inside: i64 = threads
                        .iter()
                        .filter_map(|root| root.message.replies.as_ref()?.mentions)
                        .sum();
                    room.0.mentions = (room.mentions - inside).max(0);
                }
                let at = room.last.as_ref().and_then(|last| last.sent_at);
                let at = at.or(room.created_at).unwrap_or(0);
                entries.push(Entry {
                    room,
                    thread: None,
                    at,
                });
            }
            if !whole && !self.only_threads {
                continue;
            }
            for root in threads {
                let state = root.message.replies.clone().unwrap_or_default();
                let followed = !room.muted() || state.following == Some(true);
                if followed && (!unread || state.unread.unwrap_or(0) > 0) {
                    let (room, thread) = (room.clone(), Some(root.clone()));
                    let at = state.last_at.unwrap_or(root.sent_at);
                    entries.push(Entry { room, thread, at });
                }
            }
        }
        let mut lines: Vec<Line> = vec![];
        if self.of.is_none() && !self.only_threads {
            let invitations = book.invitations.iter().cloned();
            let mut invitations = invitations.map(|one| Line::Invitation(Box::new(one)));
            if let Some(first) = invitations.next() {
                lines.push(Line::Heading(cx.text("chat.invitations.title")));
                lines.extend(std::iter::once(first).chain(invitations));
            }
            let own = book.own.clone().filter(|_| !unread);
            lines.extend(own.map(|own| Line::Agent(Box::new(own))));
        }
        if let Some(of) = self.of.as_ref().filter(|_| !self.only_threads) {
            // One's own conversation first, then the pinned ones, then by what happened last. Ignored ones keep to the
            // end.
            entries.sort_by_key(|entry| {
                let room = &entry.room;
                let last = (room.pinned_at.is_some(), !room.muted(), entry.at);
                (room.kind() != "self", std::cmp::Reverse(last))
            });
            if Shown::of(of, cx).alpha {
                entries.sort_by_key(|entry| entry.room.name(cx).to_lowercase());
            }
            lines.extend(
                entries
                    .into_iter()
                    .map(|entry| Line::Entry(Box::new(entry))),
            );
        } else {
            let pinned = |entry: &Entry| match &entry.thread {
                None => entry.room.pinned_at.unwrap_or(0),
                Some(_) => 0,
            };
            let today = cx.clock().now().date();
            let is_today = |entry: &Entry| cx.clock().at(entry.at).date() == today;
            entries
                .sort_by_key(|entry| std::cmp::Reverse((is_today(entry), pinned(entry), entry.at)));
            let first_old = entries.iter().position(|entry| !is_today(entry));
            for (at, entry) in entries.into_iter().enumerate() {
                if at == 0 && first_old != Some(0) {
                    lines.push(Line::Heading(cx.text("chat.home.today")));
                }
                if first_old == Some(at) {
                    lines.push(Line::Heading(cx.text("chat.home.earlier")));
                }
                lines.push(Line::Entry(Box::new(entry)));
            }
        }
        let kept = self.list.logical_scroll_top();
        self.list.reset(lines.len());
        self.list.scroll_to(kept);
        self.lines = lines;
        cx.notify();
    }

    fn line(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        match self.lines.get(at) {
            None => div().into_any_element(),
            Some(Line::Heading(words)) => over(words.clone(), cx),
            Some(Line::Invitation(invitation)) => self.invitation(invitation, cx),
            Some(Line::Agent(own)) => self.own(own, cx),
            Some(Line::Entry(entry)) => self.entry(entry, cx),
        }
    }

    /// Where someone asked the person into, with both answers.
    fn invitation(
        &self,
        invitation: &chat::invitation_list::Invitation,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let paint = cx.paint();
        let name = invitation.conversation_name.clone();
        let from = &invitation.invited_by.name;
        let from = cx.text_with("chat.invitations.from", &[("name", from.into())]);
        let answer = |accept: bool, label: &str, cx: &mut Context<Self>| {
            let (id, room) = (invitation.id.clone(), invitation.conversation.clone());
            let word = if accept { "accept" } else { "decline" };
            let button = small_button(SharedString::from(format!("{word} {id}")));
            let button = button.worded(cx.text(label));
            let button = if accept { button.primary() } else { button };
            button
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.answer_invitation(&id, &room, accept, window, cx);
                }))
                .named(format!("{word} {name}"))
        };
        let buttons = row()
            .gap(px(8.))
            .pt(px(6.))
            .child(answer(true, "chat.invitations.accept", cx))
            .child(answer(false, "chat.invitations.decline", cx));
        let card = column()
            .p(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(paint.outline_variant)
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(ows_ui::cut::cut(name.clone())),
            )
            .child(quiet(from, cx))
            .child(buttons);
        div()
            .w_full()
            .px(px(16.))
            .py(px(4.))
            .child(card)
            .into_any_element()
    }
    fn answer_invitation(
        &mut self,
        id: &str,
        room: &str,
        accept: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = chat::InvitationRespondInput {
            invitation: id.to_owned(),
            accept,
        };
        let room = room.to_owned();
        cx.call_in::<chat::InvitationRespond>(window, input, move |this, answer, window, cx| {
            this.book.update(cx, |book, cx| book.read_invitations(cx));
            match answer {
                Ok(_) if accept => {
                    this.book.update(cx, |book, cx| book.again(&room, cx));
                    crate::new::open_room(&room, window, cx);
                }
                Ok(_) => {}
                Err(error) => toast_problem(&error, window, cx),
            }
        });
    }

    /// The person's own agent, which is always at hand.
    fn own(&self, own: &copilot::agent_get::Agent, cx: &App) -> AnyElement {
        let face = Face {
            shape: own.face.shape.clone(),
            color: own.face.color.clone(),
            eyes: own.face.eyes.clone(),
        };
        let person = &Workspace::of(cx).me.user.name;
        let about = cx.text_with("chat.spaceAgent.of", &[("person", person.into())]);
        let line = Row {
            id: "own-agent".into(),
            name: own.name.clone().into(),
            open: self.with_agent,
            face: agent(&own.id, own.name.clone(), Some(face), "idle", FACE).into_any_element(),
            head: named_line(own.name.clone(), false),
            words: vec![quiet(about, cx).truncate()],
            at: None,
            new: None,
            tools: vec![],
        };
        let line = line.draw(cx);
        let line = line.on_click(|_, window, cx| open(Route::of(["chat", "agent"]), window, cx));
        div()
            .pt(px(6.))
            .child(placed(line.named("own-agent")))
            .into_any_element()
    }

    fn entry(&self, entry: &Entry, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let room = &entry.room;
        let name = room.name(cx);
        let thread = entry.thread.as_ref();
        let state = thread
            .and_then(|root| root.message.replies.clone())
            .unwrap_or_default();
        let (unread, mentions) = match thread {
            Some(_) => (state.unread.unwrap_or(0), state.mentions.unwrap_or(0)),
            None if room.muted() => (0, room.mentions),
            None => (room.unread, room.mentions),
        };
        // A thread whose beginning was removed opens at an answer that is there.
        let latest = state
            .latest_reply
            .as_ref()
            .filter(|latest| latest.state == "available");
        let latest_id = latest.and_then(|latest| latest.message.clone());
        let mut place = RoomPlace::of(&room.id).thread(thread.map(|root| root.id.as_str()));
        place.message = thread
            .filter(|root| root.removed.is_some())
            .and(latest_id.clone());
        // Only Home has the threads as lines of their own. Elsewhere one stands for its conversation.
        let has_threads = self.of.is_none() || self.only_threads;
        let is_open = self.open.as_ref().is_some_and(|(open, inside)| {
            let same = inside.as_deref() == thread.map(|root| root.id.as_str());
            *open == room.id && (same || !has_threads)
        });
        let words = match thread {
            Some(root) => {
                let first = said_by(&root.sender, root.line(cx), cx);
                let last = latest.and_then(|latest| {
                    let text = latest.text.clone().filter(|text| !text.is_empty());
                    let text =
                        text.map_or_else(|| kind_words(latest.kind.as_deref(), cx), Into::into);
                    Some(said_by(latest.sender.as_ref()?, text, cx))
                });
                let last = last.unwrap_or_else(|| cx.text("chat.messageUnavailable"));
                vec![first, last]
            }
            None => last_words(room, cx).into_iter().collect(),
        };
        let id = SharedString::from(match thread {
            Some(root) => root.id.clone(),
            None => room.id.clone(),
        });
        let mark = |words: &str| marks::note(cx.text(words), cx);
        let face = div()
            .relative()
            .child(room_face(room, FACE, cx))
            .children(thread.map(|_| {
                row()
                    .absolute()
                    .ends_at(px(-4.))
                    .bottom(px(-4.))
                    .size(px(18.))
                    .justify_center()
                    .rounded_full()
                    .bg(paint.surface)
                    .text_color(paint.on_surface_variant)
                    .child(symbol("forum").size(px(13.)))
            }));
        let bold = unread > 0;
        let whole = thread.is_none();
        let sign = |icon: &str, why: &str| sign(&room.id, icon, why, cx);
        let quieted = if room.muted() {
            Some("chat.notify.ignored")
        } else {
            room.paused_until(cx).map(|_| "chat.pauseNotifications")
        };
        let drafts = &self.book.read(cx).prepared;
        let draft = (whole && !is_open).then_some(drafts);
        let draft = draft.and_then(|drafts| secretary::marker(room, drafts, cx));
        let head = named_line(name.clone(), bold)
            .when(room.muted(), |head| head.opacity(0.7))
            .children((whole && room.pinned_at.is_some()).then(|| sign("keep-fill", "chat.pinned")))
            .children(
                quieted
                    .filter(|_| whole)
                    .map(|why| sign("notifications_off", why)),
            )
            .children(
                room.huddle
                    .as_ref()
                    .filter(|_| whole)
                    .map(|_| sign("headphones", "chat.huddle.started")),
            )
            .children(room.ephemeral.as_ref().map(|ends| {
                let words = mark(if ends.ended_at.is_some() {
                    "chat.ephemeral.endedBadge"
                } else {
                    "chat.ephemeral.badge"
                });
                signed(words, "schedule")
            }))
            .children((room.peer_departed == Some(true)).then(|| {
                let erased = room.peer_state.as_deref() == Some("erased");
                mark(if erased {
                    "chat.deletedUser"
                } else {
                    "chat.formerMember"
                })
            }))
            .children(
                (room.external == Some(true)).then(|| marks::outside(cx.text("chat.external"), cx)),
            )
            .children(draft);
        let words = words.into_iter().map(|words| {
            quiet(words, cx)
                .truncate()
                .when(bold, |words| words.text_color(paint.on_surface))
        });
        let new = marks::named(&room.id, unread, mentions, cx);
        let new = new.or_else(|| marks::new(unread, cx).map(IntoElement::into_any_element));
        // Something new only in threads is a dot, where the threads are no lines of their own.
        let inside = !has_threads && unread == 0 && !room.muted() && room.thread_unread > 0;
        let new = new.or_else(|| {
            let why = cx.text_with(
                "chat.unreadThreads",
                &[("count", room.thread_unread.into())],
            );
            let dot = div()
                .id(SharedString::from(format!("dot {}", room.id)))
                .size(px(8.))
                .mt(px(4.))
                .rounded_full()
                .bg(paint.primary)
                .tip(why);
            inside.then(|| dot.into_any_element())
        });
        let line = Row {
            id: id.into(),
            name: name.clone(),
            open: is_open,
            face: face.into_any_element(),
            head,
            words: words.collect(),
            at: Some(cx.clock().short(entry.at).into()),
            new,
            tools: self.tools(entry, unread, latest_id, inside, cx),
        };
        let (route, of, asked) = (place.route(), room.id.clone(), room.id.clone());
        let line = line
            .draw(cx)
            .on_click(cx.listener(move |_, _, _, cx| {
                let (room, route) = (of.clone(), route.clone());
                cx.emit(Did::Chosen { room, route });
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, event: &MouseDownEvent, _, cx| {
                    let (room, at) = (asked.clone(), event.position.into());
                    cx.emit(Did::Asked { room, at });
                }),
            );
        if thread.is_some() {
            return placed(line.named(format!("home-thread {name}")));
        }
        let held = Dragged {
            id: room.id.clone(),
            name: name.clone(),
        };
        let view = cx.entity().downgrade();
        let line = line.on_drag(held, move |held, _, _, cx| {
            let _ = view.update(cx, |_, cx| cx.emit(Did::Held));
            cx.new(|_| held.clone())
        });
        placed(line.named(format!("room {name}")))
    }

    /// What can be done with a line while the mouse is on it. `inside` is whether something is new only in its threads.
    fn tools(
        &self,
        entry: &Entry,
        unread: i64,
        latest: Option<String>,
        inside: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (room, thread) = (&entry.room, entry.thread.as_ref());
        let name = room.name(cx);
        let mut tools = vec![];
        if thread.is_none() {
            if let Some(call) = room.huddle.clone() {
                let given = [("name", (&*name).into())];
                let label = cx.text_with("chat.huddle.joinIn", &given);
                let id = SharedString::from(format!("huddle {}", room.id));
                let join = icon_button(id, "headphones", label).on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    enter::join(&call, window, cx);
                });
                tools.push(join.named(format!("huddle {name}")).into_any_element());
            }
            tools.extend(ask_unread(room, entry.at, cx));
        }
        if inside {
            let id = SharedString::from(format!("threads {}", room.id));
            let of = room.id.clone();
            let threads = icon_button(id, "forum", cx.text("chat.thread.viewAll"));
            let threads = threads.on_click(cx.listener(move |_, _, _, cx| {
                cx.stop_propagation();
                cx.emit(Did::Threads(of.clone()));
            }));
            tools.push(
                threads
                    .named(format!("new-threads {name}"))
                    .into_any_element(),
            );
        }
        let target = match thread {
            Some(_) => latest,
            None => room.last.as_ref().and_then(|last| last.id.clone()),
        };
        if unread > 0 || target.is_some() {
            let (icon, label) = if unread > 0 {
                ("mark_chat_read", "chat.markAsRead")
            } else {
                ("mark_chat_unread", "chat.markAsUnread")
            };
            let (id, root) = (room.id.clone(), thread.map(|root| root.id.clone()));
            let button = SharedString::from(format!("toggle {id} {}", entry.at));
            let toggle = icon_button(button, icon, cx.text(label));
            let toggle = toggle.on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                let target = target.clone().filter(|_| unread == 0);
                this.book.update(cx, |book, cx| {
                    book.turn(&id, root.as_deref(), target, window, cx)
                });
            }));
            tools.push(toggle.named(format!("toggle {name}")).into_any_element());
        }
        if thread.is_none() {
            let given = [("name", (&*name).into())];
            let label = cx.text_with("chat.sections.conversationActions", &given);
            let of = room.id.clone();
            let more = icon_button(SharedString::from(format!("more {of}")), "more_vert", label);
            let (measure, at) = trigger();
            let more = more
                .child(measure)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    let (room, at) = (of.clone(), at());
                    cx.emit(Did::Asked { room, at });
                }));
            tools.push(more.named(format!("room-menu {name}")).into_any_element());
        }
        tools
    }

    /// Why there is nothing in the list.
    fn nothing(&self) -> &'static str {
        let unread = self.unread.contains(&self.of);
        match self.of.as_deref() {
            _ if self.only_threads => "chat.noThreads",
            None if unread => "chat.allRead",
            _ if unread => "chat.sections.noUnread",
            None => "chat.noConversations",
            Some("direct") => "chat.noDirectMessages",
            Some("spaces") => "chat.noSpaces",
            Some(_) => "chat.sections.empty",
        }
    }
}

/// The name a line begins with.
fn named_line(name: impl Into<SharedString>, bold: bool) -> Div {
    let name = div().truncate().child(ows_ui::cut::cut(name.into()));
    let name = name.when(bold, |name| name.font_weight(FontWeight::BOLD));
    row().gap(px(6.)).child(name)
}

/// Asks the assistant what is new in a conversation. It reads what the person has not, and offers what follows from it.
fn ask_unread(room: &Room, at: i64, cx: &App) -> Option<AnyElement> {
    let closed = room.muted() || room.encrypted == Some(true) || room.kind() == "ephemeral";
    if closed || !room.is_unread() || !Workspace::of(cx).has("copilot") {
        return None;
    }
    let name = room.name(cx);
    let given = [("name", (&*name).into())];
    let route = Route::of(["copilot"])
        .with("new", "1")
        .with("unread", room.id.clone());
    let ask = icon_button(
        SharedString::from(format!("ask {at}")),
        "app-agent",
        cx.text_with("chat.askUnread", &given),
    );
    let ask = ask.small().on_click(move |_, window, cx| {
        cx.stop_propagation();
        beside::ask(route.clone(), window, cx);
    });
    Some(ask.named(format!("ask {name}")).into_any_element())
}

/// Who said something, in front of what it was.
fn said_by(sender: &chat::message_get::Sender, words: SharedString, cx: &App) -> SharedString {
    let me = &Workspace::of(cx).me.user.id;
    let name = if sender.kind == "person" && sender.id == *me {
        cx.text("chat.you").to_string()
    } else if sender.state.as_deref() == Some("erased") {
        cx.text("chat.deletedUser").to_string()
    } else if sender.kind == "person" {
        sender.name.split(' ').next().unwrap_or_default().to_owned()
    } else {
        sender.name.clone()
    };
    format!("{name}: {words}").into()
}
/// What a message without words is.
fn kind_words(kind: Option<&str>, cx: &App) -> SharedString {
    cx.text(match kind {
        Some("voice") => "chat.voice.message",
        Some("meeting") => "chat.meeting",
        _ => "chat.attachment",
    })
}
/// What an app wrote without the address at its end, such as `Open in Approvals: /#/approvals/4c1d`. The message has a
/// button for it, and in a preview it only takes the place of the words.
fn without_address(words: &str) -> &str {
    let Some(at) = words.rfind(": /#/") else {
        return words;
    };
    let is_last = !words[at + 2..].contains(' ');
    let lead = words[..at].rfind(" Open in ").filter(|_| is_last);
    lead.map_or(words, |lead| words[..lead].trim_end())
}
/// What was said last in a conversation.
fn last_words(room: &Room, cx: &App) -> Option<SharedString> {
    if let Some(ephemeral) = &room.ephemeral {
        return Some(match (&ephemeral.ended_at, &room.last) {
            (Some(_), _) => cx.text("chat.ephemeral.endedPreview"),
            (None, Some(_)) => cx.text("chat.ephemeral.preview"),
            (None, None) => return None,
        });
    }
    let last = room.last.as_ref()?;
    let words = match (&last.card, &last.snippet) {
        (Some(card), _) if card.state == "ok" => {
            let kind = format!("chat.kind.{}", card.kind.as_deref().unwrap_or("upload"));
            let kind = cx
                .language()
                .text_if(&kind)
                .unwrap_or_else(|| cx.text("chat.kind.upload"));
            let (kind, title) = (kind.to_string(), card.name.clone().unwrap_or_default());
            cx.text_with(
                "chat.preview.card",
                &[("kind", (&kind).into()), ("title", (&title).into())],
            )
        }
        (Some(_), _) => cx.text("chat.preview.sharedFile"),
        (None, Some(words)) if !words.is_empty() => without_address(words).to_owned().into(),
        _ if last.removed == Some(true) => cx.text("chat.messageRemoved"),
        _ => kind_words((last.voice == Some(true)).then_some("voice"), cx),
    };
    Some(said_by(last.sender.as_ref()?, words, cx))
}

impl Render for Home {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (unread, only_threads) = (self.unread.contains(&self.of), self.only_threads);
        let label = cx.text("chat.unreadOnly");
        let unread = pieces::filter("only-unread", label, unread, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.unread.remove(&this.of) {
                    this.unread.insert(this.of.clone());
                }
                this.arrange(cx);
            }))
            .named("only-unread");
        let threads = pieces::filter("only-threads", cx.text("chat.threads"), only_threads, cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.show_threads(!this.only_threads, cx);
            }))
            .named("only-threads");
        let filters = row()
            .flex_none()
            .gap(px(6.))
            .px(px(16.))
            .pt(px(10.))
            .pb(px(4.))
            .child(unread)
            .child(threads);
        let rooms = &self.book.read(cx).rooms;
        let body = match rooms {
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, _, cx| {
                    this.book.update(cx, |book, cx| book.read(cx));
                });
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(_) if self.lines.is_empty() => {
                empty("comment", cx.text(self.nothing()), None, cx).into_any_element()
            }
            Loaded::Ready(_) => {
                let view = cx.entity();
                let line = move |at, _: &mut Window, cx: &mut App| {
                    view.update(cx, |this, cx| this.line(at, cx))
                };
                list(self.list.clone(), line).size_full().into_any_element()
            }
        };
        column()
            .relative()
            .size_full()
            .child(filters)
            .child(div().flex_1().min_h_0().child(body))
            .named("home-list")
    }
}

#[cfg(test)]
mod tests {
    use super::without_address;

    #[test]
    fn a_preview_ends_before_the_address_an_app_wrote() {
        let told = "Approval requested: Trip Travel - 6800 Open in Approvals: /#/approvals/5d70";
        assert_eq!(
            without_address(told),
            "Approval requested: Trip Travel - 6800"
        );
        for whole in [
            "See: /#/chat",
            "Open in Drive: /#/drive now",
            "Good morning",
        ] {
            assert_eq!(without_address(whole), whole);
        }
    }
}
