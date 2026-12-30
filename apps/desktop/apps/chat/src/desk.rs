//! What people wrote to the person, for the desk of the Workbench: one bubble for each, answered where it stands. The
//! page's is `modules/chat/client/MessagesWidget.tsx`.

mod acts;
mod draw;
mod files;
mod room;
mod row;
mod small;
mod talk;

use crate::{
    text::snippet,
    wire::{ListPosts, ListRooms, Post, Room, again},
};
use gpui::{
    App, Context, Entity, FocusHandle, IntoElement, Render, SharedString, Subscription, Task,
    Window, prelude::*,
};
use ows_api::chat;
use ows_client::api::Answer;
use ows_ui::{
    Calls, Loaded, Words,
    desk::{self, Frame, Size, Tile, Write},
};
use std::{rc::Rc, time::Duration};
use talk::{Line, Talk};

/// What it hears of. An answer here is an event of its own.
const EVENTS: &[&str] = &[
    "chat.message.",
    "chat.read.",
    "chat.conversation.",
    "chat.reaction.",
];
/// How long one's own words stay beside what they answer before the next conversation takes the place.
const LINGER: Duration = Duration::from_millis(4500);
/// How many conversations are looked at, and of how many of those what was said before is read where the last message
/// was taken back.
const ROOMS: i64 = 20;
const FILLED: usize = 6;

/// What the person just answered, and the conversation as it was when they did. Without words it was a thumb.
#[derive(Clone)]
pub struct Said {
    talk: Rc<Talk>,
    id: String,
    text: Option<SharedString>,
}
/// A line that is written, and the conversation it is for.
struct Written {
    room: String,
    line: Entity<Write>,
    _heard: [Subscription; 3],
}
/// Words that were not sent, or were taken back: they stand in the line again.
struct Kept {
    room: String,
    text: SharedString,
    focus: bool,
}

pub struct Messages {
    frame: Frame,
    rooms: Loaded<Vec<Room>>,
    /// Which answer the rooms are, so that what an older one lacked is not put over a newer one.
    turn: usize,
    talks: Vec<Rc<Talk>>,
    busy: bool,
    /// The conversation the person turned to. It keeps its place, whatever comes in meanwhile.
    front: Option<String>,
    said: Option<Said>,
    lingers: Option<Task<()>>,
    written: Option<Written>,
    kept: Option<Kept>,
    /// What was said lately in the conversation that is carried on here, and which that is.
    posts: Option<(String, Vec<Post>)>,
    asked: Option<(String, i64)>,
    focus: FocusHandle,
    /// The bubble the keyboard goes back to when its answer is given up.
    left: (FocusHandle, Option<String>),
    _follows: Option<Subscription>,
}

impl Tile for Messages {
    fn new(frame: Frame, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let again = |view: &mut Self, cx: &mut Context<Self>| view.read(cx);
        let follows = (!frame.sample).then(|| cx.follow(EVENTS, again));
        let mut view = Self {
            frame,
            rooms: Loaded::Waiting,
            turn: 0,
            talks: vec![],
            busy: false,
            front: None,
            said: None,
            lingers: None,
            written: None,
            kept: None,
            posts: None,
            asked: None,
            focus: cx.focus_handle(),
            left: (cx.focus_handle(), None),
            _follows: follows,
        };
        view.read(cx);
        view
    }
    fn frame(&mut self, frame: Frame, _: &mut Window, cx: &mut Context<Self>) {
        let same = (self.frame.size, self.frame.compact) == (frame.size, frame.compact);
        self.frame = frame;
        if same {
            if let Some(written) = &self.written {
                written.line.update(cx, |line, cx| line.frame(frame, cx));
            }
            return;
        }
        // The line looks different in every size: what stands in it goes along.
        if let Some(written) = self.written.take() {
            let text = written.line.read(cx).said(cx);
            self.kept = (!text.is_empty()).then_some(Kept {
                room: written.room,
                text,
                focus: false,
            });
        }
    }
    fn is_empty(&self) -> bool {
        !self.frame.sample && self.rooms.ready().is_some() && self.talks.is_empty()
    }
    fn headline(&self, cx: &App) -> Option<SharedString> {
        let count = self.waiting();
        (count > 0).then(|| cx.text_with("chat.desk.headline", &[("count", count.into())]))
    }
    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.read(cx);
    }
}

/// Whether the last message was taken back, so that what was said before it stands again.
fn is_bare(room: &Room) -> bool {
    let bare = |last: &chat::conversation_list::Last| {
        last.snippet.as_deref().unwrap_or_default().is_empty()
            && last.card.is_none()
            && last.voice != Some(true)
    };
    room.kind() != "ephemeral" && room.last.as_ref().is_some_and(bare)
}
fn last_of(post: &Post) -> chat::conversation_list::Last {
    chat::conversation_list::Last {
        id: Some(post.id.clone()),
        sender: Some(again(&post.sender)),
        sent_at: Some(post.sent_at),
        snippet: Some(snippet(&post.text, 140)),
        ..Default::default()
    }
}

/// Reading.
impl Messages {
    fn read(&mut self, cx: &mut Context<Self>) {
        if self.frame.sample {
            self.rooms = Loaded::Ready(talk::samples(cx));
            self.tell(cx);
            return;
        }
        let input = chat::ConversationListInput {
            limit: Some(ROOMS),
            ..Default::default()
        };
        cx.read::<ListRooms>("desk", input, Self::heard);
        self.asked = None;
        cx.notify();
    }
    fn heard(&mut self, answer: Answer<Vec<Room>>, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        let mut rooms = match answer {
            Ok(rooms) => rooms,
            Err(error) => {
                self.rooms.take(Err(error));
                return cx.notify();
            }
        };
        if !rooms.iter().take(FILLED).any(is_bare) {
            return self.take(rooms, cx);
        }
        cx.work(
            move |api| {
                for room in rooms.iter_mut().take(FILLED).filter(|room| is_bare(room)) {
                    let input = chat::MessageListInput {
                        conversation: room.id.clone(),
                        limit: Some(6),
                        ..Default::default()
                    };
                    let posts = api.call::<ListPosts>(&input).unwrap_or_default();
                    let mut before = posts.messages.iter().rev();
                    let before = before.find(|post| post.is_whole() && !post.text.is_empty());
                    if let Some(before) = before {
                        room.0.last = Some(last_of(before));
                    }
                }
                rooms
            },
            move |view, rooms, cx| {
                if view.turn == turn {
                    view.take(rooms, cx);
                }
            },
        );
    }
    fn take(&mut self, rooms: Vec<Room>, cx: &mut Context<Self>) {
        self.rooms = Loaded::Ready(rooms);
        self.tell(cx);
        cx.notify();
    }
    /// Reckons what there is to tell.
    fn tell(&mut self, cx: &App) {
        let rooms = self.rooms.ready().map_or(&[][..], Vec::as_slice);
        let talks = talk::talks(rooms, &talk::me(cx), cx);
        self.talks = talks.into_iter().map(Rc::new).collect();
    }
    fn waiting(&self) -> usize {
        self.talks.iter().filter(|talk| talk.waiting).count()
    }
    /// Reads what was said lately in the conversation that is shown, where it is not read yet.
    fn look_at(&mut self, talk: &Talk, cx: &mut Context<Self>) {
        let most = if self.is_wide() { 20 } else { 12 };
        let asks = (talk.room.id.clone(), most);
        if self.frame.sample || talk.sealed || self.asked.as_ref() == Some(&asks) {
            return;
        }
        self.asked = Some(asks.clone());
        let input = chat::MessageListInput {
            conversation: talk.room.id.clone(),
            limit: Some(most),
            ..Default::default()
        };
        cx.call::<ListPosts>(input, move |view, answer, cx| {
            if let Ok(posts) = answer
                && view.asked.as_ref() == Some(&asks)
            {
                view.posts = Some((asks.0, posts.messages));
                cx.notify();
            }
        });
    }
    /// What was said lately in a conversation. Until it is here, and where it stays sealed, the last thing said stands
    /// alone.
    fn lines(&self, talk: &Talk, said: Option<&Said>, cx: &App) -> Vec<Line> {
        let me = talk::me(cx);
        let mut lines = match &self.posts {
            _ if self.frame.sample && talk.room.id == "maya" => talk::sample_lines(cx),
            Some((room, posts)) if *room == talk.room.id && !talk.sealed => {
                let lines = posts.iter();
                lines
                    .filter_map(|post| talk::line(post, &talk.room, &me, cx))
                    .collect()
            }
            _ => vec![],
        };
        if lines.is_empty() {
            lines.push(Line {
                id: talk.last.clone(),
                text: talk.text.clone(),
                mine: talk.mine,
                by: talk.by.clone(),
                ..Default::default()
            });
        }
        if let Some(Said { id, text, .. }) = said
            && let Some(text) = text
            && lines.iter().all(|line| line.id != *id)
        {
            lines.push(Line {
                id: id.clone(),
                text: text.clone(),
                mine: true,
                ..Default::default()
            });
        }
        lines
    }
    /// It carries a conversation on, and does not go on to the next after an answer.
    fn stays(&self) -> bool {
        matches!(self.frame.size, Size::Large | Size::Xlarge)
    }
    fn is_wide(&self) -> bool {
        self.frame.size == Size::Xlarge && !self.frame.compact
    }
}

impl Render for Messages {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tints = self.frame.tints(cx);
        if let Loaded::Failed(_) = self.rooms {
            let retry = cx.listener(|view, _, _, cx| {
                view.rooms = Loaded::Waiting;
                view.read(cx);
            });
            return desk::problem(&self.frame, retry, cx).into_any_element();
        }
        if self.rooms.ready().is_none() {
            return desk::body(&self.frame, &tints, false)
                .child(desk::waits(cx))
                .into_any_element();
        }
        // The language can change, and a message can pass its time.
        self.tell(cx);
        let said = self.said.clone().filter(|_| !self.stays());
        let held = said.map(|said| said.talk).or_else(|| {
            let front = self.front.as_ref()?;
            let mut talks = self.talks.iter();
            talks.find(|talk| talk.room.id == *front).cloned()
        });
        let Some(talk) = held.clone().or_else(|| self.talks.first().cloned()) else {
            let none = cx.text("chat.desk.none");
            return desk::body(&self.frame, &tints, false)
                .child(desk::empty(none, None, None, &self.frame, &tints))
                .into_any_element();
        };
        let said = self.said.clone();
        let own = said.filter(|said| said.talk.room.id == talk.room.id);
        let shown = match self.frame.size {
            Size::Icon => self.icon(&talk, window, cx),
            Size::Small => self.small(&talk, own.as_ref(), held.is_some(), window, cx),
            Size::Medium if held.is_some() => self.answer(&talk, own.as_ref(), window, cx),
            Size::Medium => self.row(window, cx),
            Size::Large | Size::Xlarge => self.room(&talk, own.as_ref(), window, cx),
        };
        desk::body(&self.frame, &tints, false)
            .track_focus(&self.focus)
            .child(shown)
            .into_any_element()
    }
}
