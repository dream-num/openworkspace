//! One timeline: the messages of a conversation or of a thread in it, and the field below them. It holds its place
//! while older messages come in above, and stays at the end while new ones arrive.

mod news;

use crate::{
    actions::Held,
    arrange,
    at_work::Windows,
    book::Book,
    catchup::CatchUp,
    composer::{Composer, Extra, Spoken},
    draft::{Draft, Quoted},
    frame, message,
    pointing::Pointed,
    poll,
    proposal::Minutes,
    receipts::Receipts,
    sending::Unsent,
    style::{Layout, MOST, Style},
    survey,
    tasks::{Wanted, ask_task},
    translate::Read,
    wire::{ListPosts, Post, Posts, Room},
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FollowMode, InteractiveElement, IntoElement,
    ListAlignment, ListOffset, ListState, ParentElement, Pixels, Point, Render, SharedString,
    Styled, Subscription, Window, canvas, div, linear_color_stop, linear_gradient, list,
    prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use ows_api::chat;
use ows_ui::{
    CallError, Calls, Loaded, Named, Paints, Sides, When, Words, Workspace,
    parts::{
        column, empty, failed, icon_button, lifted, row, symbol, toast, toast_problem, waiting_rows,
    },
    voice::Player,
};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
};

const PAGE: i64 = 50;

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Day(SharedString),
    /// Everything below is new to the person.
    New,
    /// `headed` shows who wrote it; one that follows closely does not.
    Post {
        id: String,
        headed: bool,
    },
    Unsent(String),
    /// How many answered the message a thread began with, between it and the answers.
    Replies(i64),
    /// The message a thread began with is from before the person came.
    Unshared,
}

pub struct Timeline {
    pub book: Entity<Book>,
    pub room: Room,
    room_revision: u64,
    pub thread: Option<String>,
    pub root: Option<Post>,
    state: Loaded<()>,
    posts: Vec<Post>,
    older: bool,
    newer: bool,
    reading: bool,
    /// Something came while messages were read already.
    late: bool,
    pub rows: Vec<Row>,
    places: HashMap<String, usize>,
    pub list: ListState,
    /// The row after the last one in sight, as of the last scroll.
    seen_to: usize,
    /// Where the person had read to when they came, for the line above what is new.
    came_at: Option<i64>,
    read_to: i64,
    pub unsent: Vec<Unsent>,
    pub composer: Entity<Composer>,
    /// What the person recalled just now, to be written again as long as the workspace allows it.
    pub recalled: HashMap<String, Draft>,
    /// Which message the pointer is on, and which one the keyboard came to.
    pub pointed: Pointed,
    pub focused: Option<String>,
    /// Where the menu opens of the message that Tab came to.
    pub focused_at: Rc<Cell<Point<Pixels>>>,
    /// How messages look to the person.
    pub style: Style,
    /// How wide the list is. It cannot be asked while it lays its rows out.
    wide: Rc<Cell<Pixels>>,
    pub held: Option<Held>,
    /// The person marked something unread here: it stays so until they go on.
    pub kept_unread: bool,
    /// The message a link led to.
    pub target: Option<String>,
    /// What is picked of the polls that are answered with a button, by the poll.
    pub picked: HashMap<String, Vec<i64>>,
    /// What was chosen for the minutes of meetings that wait to be confirmed, by the meeting.
    pub minutes: HashMap<String, Minutes>,
    /// The messages whose cards are doing something.
    pub busy: HashSet<String>,
    /// Why the workspace did not do what was asked with a card, and what it said where it did, by the same ids.
    pub refused: HashMap<String, SharedString>,
    pub answered: HashMap<String, SharedString>,
    /// What plays the recordings, by the message.
    pub players: HashMap<String, (Entity<Player>, Subscription)>,
    /// The recordings whose words are shown.
    pub unfolded: HashSet<String>,
    /// The messages of people one has blocked that are shown nevertheless.
    pub revealed: HashSet<String>,
    /// The messages in the reader's own language.
    pub read_in: HashMap<String, Read>,
    /// Why the workspace did not translate what was asked of it.
    pub untranslated: Option<SharedString>,
    /// Where a message that was taken back here still stands, on a platform the conversation is connected to.
    pub left_behind: Option<SharedString>,
    pub receipts: Receipts,
    /// What the agent can sum up of what was unread when the conversation was opened.
    pub catchup: Option<(Entity<CatchUp>, Subscription)>,
    /// What a program on the person's computer does for them, under the messages that asked for it.
    pub windows: Windows,
    pub replies: RefCell<HashMap<String, crate::secretary::Reply>>,
    _subscriptions: Vec<Subscription>,
}

impl Timeline {
    pub fn new(
        book: Entity<Book>,
        room: Room,
        thread: Option<String>,
        message: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let composer = {
            let (book, room, thread) = (book.clone(), room.clone(), thread.clone());
            cx.new(|cx| Composer::new(book, room, thread, window, cx))
        };
        let written = cx.subscribe_in(&composer, window, Self::written);
        let extra = cx.subscribe_in(&composer, window, |this, _, extra: &Extra, window, cx| {
            this.add(extra, window, cx);
        });
        let spoken = cx.subscribe_in(&composer, window, |this, _, Spoken(post), window, cx| {
            this.kept_unread = false;
            this.put(post.clone());
            this.lay(cx);
            this.latest(window, cx);
        });
        let live = cx.subscribe(&Workspace::hub(cx), |this, _, news, cx| this.hear(news, cx));
        let back = cx.observe_window_activation(window, Self::mark_read_in);
        // A thread is read from its first message on, and a conversation up from its last.
        let begins = match &thread {
            Some(_) => ListAlignment::Top,
            None => ListAlignment::Bottom,
        };
        let list = ListState::new(0, begins, px(600.));
        list.set_follow_mode(FollowMode::Tail);
        let view = cx.weak_entity();
        list.set_scroll_handler(move |event, window, cx| {
            let (first, last) = (event.visible_range.start, event.visible_range.end);
            let view = view.clone();
            // The list cannot be asked where it stands before it has moved.
            window.defer(cx, move |window, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.seen_to = last;
                    // The event tells where the list stood before.
                    let first = first.min(this.list.logical_scroll_top().item_ix);
                    if first < 8 && this.older {
                        this.read_older(cx);
                    }
                    if last + 8 > this.rows.len() && this.newer {
                        this.read_newer(cx);
                    }
                    this.mark_read(window, cx);
                    cx.notify();
                });
            });
        });
        let came_at = room.read_position;
        let style = book.read(cx).style.style;
        let mut this = Self {
            book,
            room,
            room_revision: 0,
            thread,
            root: None,
            state: Loaded::Waiting,
            posts: vec![],
            older: false,
            newer: false,
            reading: false,
            late: false,
            rows: vec![],
            places: HashMap::new(),
            list,
            seen_to: usize::MAX,
            came_at,
            read_to: came_at.unwrap_or(0),
            unsent: vec![],
            composer,
            recalled: HashMap::new(),
            pointed: Pointed::default(),
            focused: None,
            style,
            focused_at: Rc::default(),
            wide: Rc::default(),
            held: None,
            kept_unread: false,
            target: message.clone(),
            picked: HashMap::new(),
            minutes: HashMap::new(),
            busy: HashSet::new(),
            refused: HashMap::new(),
            answered: HashMap::new(),
            players: HashMap::new(),
            unfolded: HashSet::new(),
            revealed: HashSet::new(),
            read_in: HashMap::new(),
            untranslated: None,
            left_behind: None,
            receipts: Receipts::default(),
            catchup: None,
            windows: Windows::default(),
            replies: RefCell::default(),
            _subscriptions: vec![written, extra, spoken, live, back],
        };
        let drafts = cx.observe(&this.book, |this, _, cx| {
            this.restyle(cx);
            this.drafts_changed(cx);
        });
        this._subscriptions.push(drafts);
        // One that was under way when the client ended may have arrived: sending it again under its id is safe.
        let unsent: Option<Vec<Unsent>> = Workspace::of(cx).own(&this.unsent_place());
        this.unsent = unsent.unwrap_or_default();
        this.deliver_all(cx);
        this.read(message, window, cx);
        this.follow_work(cx);
        this.watch_receipts(window, cx);
        this.watch_end(window, cx);
        this
    }

    fn page(&self) -> chat::MessageListInput {
        chat::MessageListInput {
            conversation: self.room.id.clone(),
            thread: self.thread.clone(),
            limit: Some(PAGE),
            ..Default::default()
        }
    }

    /// Reads the latest messages, or those around one.
    fn read(&mut self, around: Option<String>, window: &Window, cx: &mut Context<Self>) {
        let mut input = self.page();
        input.around = around.clone();
        cx.call_in::<ListPosts>(window, input, move |this, answer, window, cx| {
            match answer {
                Ok(page) => {
                    this.posts.clear();
                    (this.older, this.newer) = (page.older, page.newer);
                    this.root = page.root.clone();
                    this.state = Loaded::Ready(());
                    this.take(page, cx);
                    match around.and_then(|id| this.row_of(&id)) {
                        Some(at) => this.reveal(at),
                        None => this.list.scroll_to_end(),
                    }
                    this.mark_read(window, cx);
                }
                // One message that cannot be found leaves what is on the screen as it is.
                Err(error) if this.state.ready().is_some() => toast_problem(&error, window, cx),
                Err(error) => this.state = Loaded::Failed(error),
            }
            cx.notify();
        });
    }

    fn read_older(&mut self, cx: &mut Context<Self>) {
        let Some(first) = self.posts.first().map(|post| post.position) else {
            return;
        };
        if std::mem::replace(&mut self.reading, true) {
            return;
        }
        let mut input = self.page();
        input.before = Some(first);
        cx.call::<ListPosts>(input, |this, answer, cx| {
            this.reading = false;
            if let Ok(page) = answer {
                this.older = page.older;
                this.take(page, cx);
            }
            this.catch_up(cx);
        });
    }

    fn take(&mut self, page: Posts, cx: &mut Context<Self>) {
        for post in page.messages {
            self.put(post);
        }
        self.lay(cx);
        self.translate_all(cx);
    }
    pub fn put(&mut self, post: Post) {
        self.unsent.retain(|unsent| unsent.id != post.id);
        let at = self
            .posts
            .binary_search_by_key(&post.position, |kept| kept.position);
        match at {
            Ok(at) => self.posts[at] = post,
            Err(at) => self.posts.insert(at, post),
        }
    }

    /// Goes to a message: at once where it is laid out, else by reading what stands around it.
    pub fn jump(&mut self, id: &str, window: &Window, cx: &mut Context<Self>) {
        self.target = Some(id.to_owned());
        match self.row_of(id) {
            Some(at) => self.reveal(at),
            None => self.read(Some(id.to_owned()), window, cx),
        }
        cx.notify();
    }
    /// How the messages are laid out in the room there is.
    pub fn layout(&self) -> Layout {
        Layout::new(self.style, self.wide.get())
    }
    /// Where the buttons over the words of others begin: at the words, and further out where there is little room.
    pub fn words_at(&self) -> Pixels {
        let layout = self.layout();
        let wide = self.wide.get() - layout.margin * 2.;
        px(layout.words()).min(wide * 0.12)
    }
    /// How wide a line of cards may be: what is left beside the faces, as far as the eye follows a line.
    pub fn room_for_cards(&self) -> Pixels {
        let most = px(crate::resource::LINE);
        match self.layout().room(self.wide.get()) {
            room if room > px(0.) => room.min(most),
            _ => most,
        }
    }
    /// Draws the messages another way, where the person's choice changed.
    pub fn restyle(&mut self, cx: &App) {
        let style = self.book.read(cx).style.style;
        if std::mem::replace(&mut self.style, style) != style {
            self.list.remeasure();
        }
    }
    /// Brings a row into sight. The list would stay at its end otherwise, as it does while messages arrive.
    fn reveal(&mut self, at: usize) {
        let view = self.list.viewport_bounds();
        let there = self.list.bounds_for_item(at);
        if there.is_some_and(|row| row.top() >= view.top() && row.bottom() <= view.bottom()) {
            return;
        }
        self.seen_to = at + 1;
        self.list.scroll_to(ListOffset {
            item_ix: at,
            offset_in_item: px(0.),
        });
    }
    /// Goes back to what was said last.
    pub fn latest(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.target = None;
        if self.newer {
            self.read(None, window, cx);
        }
        self.seen_to = usize::MAX;
        self.list.scroll_to_end();
        cx.notify();
    }
    /// Whether the person stands above what was said last. After a quick scroll the list does not know the heights of
    /// all rows, and so not where its end is.
    fn is_away(&self) -> bool {
        let ends = self.list.is_scrolled_to_end();
        let ends = ends.unwrap_or(self.list.is_following_tail() || self.seen_to >= self.rows.len());
        self.newer || !ends
    }

    /// Asks for what is posted as a card of its own.
    fn add(&mut self, extra: &Extra, window: &mut Window, cx: &mut Context<Self>) {
        let thread = self.thread.clone();
        match extra {
            Extra::EditLast => self.edit_last(window, cx),
            Extra::Poll => poll::ask_poll(&self.room, thread, window, cx),
            Extra::Survey => survey::ask_survey(&self.room, thread, window, cx),
            Extra::Meeting => arrange::ask_meeting(&self.room, thread, window, cx),
            Extra::Task => {
                let room = self.room.clone();
                let me = Workspace::of(cx).me.user.id.clone();
                let mut people = vec![(me.clone(), cx.text("chat.you"))];
                let others = room.people().iter().filter(|one| one.id != me);
                people.extend(others.map(|one| (one.id.clone(), one.name.clone().into())));
                // A space has a list of its own, which its board names. Elsewhere the task is one's own.
                if !room.is_space() {
                    let wanted = Wanted {
                        people: people.into_iter().take(1).collect(),
                        ..Wanted::default()
                    };
                    return ask_task(wanted, told_task, window, cx);
                }
                let input = chat::TodosBoardInput {
                    conversation: room.id.clone(),
                };
                cx.call_in::<chat::TodosBoard>(window, input, |_, board, window, cx| match board {
                    Ok(board) => {
                        let wanted = Wanted {
                            list: Some(board.list),
                            people,
                            ..Wanted::default()
                        };
                        ask_task(wanted, told_task, window, cx);
                    }
                    Err(error) => toast_problem(&error, window, cx),
                });
            }
        }
    }

    pub fn quote(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(post) = self.post(id) else { return };
        let quoted = Quoted {
            id: post.id.clone(),
            name: post.sender.name.clone(),
            words: post.line(cx).to_string(),
        };
        self.composer
            .update(cx, |composer, cx| composer.quote(quoted, window, cx));
    }
    pub fn edit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(post) = self.post(id).cloned() {
            self.composer
                .update(cx, |composer, cx| composer.edit(&post, window, cx));
        }
    }
    /// Puts what was recalled into the field, to be sent again.
    pub fn write(&mut self, draft: Draft, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |composer, cx| composer.start(draft, window, cx));
    }

    /// The messages that are there, in their order, without the one a thread began with.
    pub fn posts(&self) -> impl DoubleEndedIterator<Item = &Post> {
        self.posts.iter()
    }
    /// Lets go of the messages that are not to be kept.
    pub fn keep_posts(&mut self, keep: impl FnMut(&Post) -> bool) {
        self.posts.retain(keep);
    }
    /// Lays a message out again, after its height may have changed.
    pub fn measure(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(at) = self.row_of(id) {
            self.list.remeasure_items(at..at + 1);
        }
        cx.notify();
    }

    /// Something was asked with a card: what came of it before is no longer said.
    pub fn begins(&mut self, id: &str, cx: &mut Context<Self>) {
        self.busy.insert(id.to_owned());
        self.refused.remove(id);
        self.answered.remove(id);
        self.measure(id, cx);
    }
    pub fn refuse(&mut self, id: &str, error: &CallError, cx: &mut Context<Self>) {
        self.refused.insert(id.to_owned(), cx.problem(error));
        self.measure(id, cx);
    }
    pub fn refusal(&self, id: &str, cx: &App) -> Option<AnyElement> {
        let why = self.refused.get(id).cloned();
        why.map(|why| frame::refusal(why, cx))
    }

    pub fn measure_new(&mut self, cx: &mut Context<Self>) {
        if let Some(at) = self.rows.iter().position(|row| *row == Row::New) {
            self.list.remeasure_items(at..at + 1);
        }
        cx.notify();
    }

    pub fn post_mut(&mut self, id: &str) -> Option<&mut Post> {
        if self.root.as_ref().is_some_and(|root| root.id == id) {
            return self.root.as_mut();
        }
        self.posts.get_mut(*self.places.get(id)?)
    }
    pub fn post(&self, id: &str) -> Option<&Post> {
        if let Some(root) = self.root.as_ref().filter(|root| root.id == id) {
            return Some(root);
        }
        self.posts.get(*self.places.get(id)?)
    }
    pub fn row_of(&self, id: &str) -> Option<usize> {
        let is_it = |row: &Row| matches!(row, Row::Post { id: here, .. } if here == id);
        self.rows.iter().position(is_it)
    }

    /// Lays the messages out as rows, and tells the list only what differs, so that it keeps its place.
    pub fn lay(&mut self, cx: &mut Context<Self>) {
        let me = Workspace::of(cx).me.user.id.clone();
        let mut rows: Vec<Row> = vec![];
        let mut before: Option<&Post> = None;
        let threaded = self.thread.is_some();
        let mut marked = threaded;
        if threaded {
            let root = self.root.as_ref();
            rows.push(root.map_or(Row::Unshared, |root| Row::Post {
                id: root.id.clone(),
                headed: true,
            }));
            let told = root.and_then(|root| root.replies.as_ref()?.replies);
            let here = i64::try_from(self.posts.len()).unwrap_or(0);
            rows.push(Row::Replies(told.unwrap_or(here)));
        }
        for post in &self.posts {
            let day = cx.clock().day(post.sent_at);
            let new_day = before.is_none_or(|before| cx.clock().day(before.sent_at) != day);
            if new_day && !threaded {
                rows.push(Row::Day(day.into()));
            }
            let is_new = self.came_at.is_some_and(|came_at| post.position > came_at);
            let begins = !marked && is_new && post.notice.is_none() && !post.is_mine(&me);
            if begins {
                rows.push(Row::New);
                marked = true;
            }
            let follows = before.is_some_and(|before| post.continues(before));
            rows.push(Row::Post {
                id: post.id.clone(),
                headed: threaded || new_day || begins || !follows,
            });
            before = Some(post);
        }
        self.lay_players(cx);
        let places = self.posts.iter().enumerate();
        self.places = places.map(|(at, post)| (post.id.clone(), at)).collect();
        rows.extend(
            self.unsent
                .iter()
                .map(|unsent| Row::Unsent(unsent.id.clone())),
        );

        let same = |(one, other): &(&Row, &Row)| one == other;
        let head = self.rows.iter().zip(&rows).take_while(same).count();
        let most = self.rows.len().min(rows.len()) - head;
        let ends = self.rows.iter().rev().zip(rows.iter().rev());
        let tail = ends.take(most).take_while(same).count();
        // What stands at the top may be replaced itself, such as the name of the day: hold on to the message below it.
        let top = self.list.logical_scroll_top();
        let held = self
            .rows
            .iter()
            .enumerate()
            .skip(top.item_ix)
            .find_map(|(at, row)| {
                matches!(row, Row::Post { .. }).then(|| (row.clone(), at == top.item_ix))
            });
        let follows = self.list.is_following_tail();
        self.list
            .splice(head..self.rows.len() - tail, rows.len() - tail - head);
        self.rows = rows;
        if self.rows.contains(&Row::New) {
            self.offer_summary(cx);
        }
        if let (false, Some((held, whole))) = (follows, held)
            && let Some(at) = self.rows.iter().position(|row| *row == held)
        {
            self.list.scroll_to(ListOffset {
                item_ix: at,
                offset_in_item: if whole { top.offset_in_item } else { px(0.) },
            });
        }
        cx.notify();
    }

    fn mark_read_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mark_read(window, cx);
    }
    /// How many messages of others came while the end was out of sight. Of a part of the past nobody knows it.
    fn missed(&self, cx: &App) -> i64 {
        if self.newer {
            return 0;
        }
        let me = &Workspace::of(cx).me.user.id;
        let after = self.posts.iter().rev();
        let after = after.take_while(|post| post.position > self.read_to);
        after.filter(|post| !post.is_mine(me)).count() as i64
    }

    /// Whoever sees the end of an active window has read it.
    fn mark_read(&mut self, window: &Window, cx: &mut Context<Self>) {
        let at_end = self.list.is_following_tail() || self.list.is_scrolled_to_end() == Some(true);
        let Some(last) = self.posts.last() else {
            return;
        };
        if !at_end
            || self.newer
            || self.kept_unread
            || self.sums_up(cx)
            || last.position <= self.read_to
            || !window.is_window_active()
        {
            return;
        }
        self.read_to = last.position;
        let input = chat::ReadMarkInput {
            conversation: self.room.id.clone(),
            thread: self.thread.clone(),
            message: Some(last.id.clone()),
            all: None,
        };
        cx.call::<chat::ReadMark>(input, |_, _, _| {});
    }

    fn line(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let row = self.row(at, window, cx);
        // A thread has more room above its first message, which goes away with it.
        let begins = at == 0 && self.thread.is_some();
        div()
            .w_full()
            .px(self.layout().margin)
            .when(begins, |line| line.pt(px(16.)))
            .child(row)
            .into_any_element()
    }
    fn row(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let paint = cx.paint();
        let line = |color| div().flex_1().h(px(1.)).bg(color);
        match self.rows.get(at) {
            Some(Row::Day(day)) => row()
                .w_full()
                .gap(px(12.))
                .px(px(24.))
                .pt(px(16.))
                .pb(px(8.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(ows_ui::MEDIUM)
                .text_color(paint.on_surface_variant)
                .child(line(paint.divider_soft))
                .says(day.clone())
                .child(line(paint.divider_soft))
                .into_any_element(),
            Some(Row::Replies(count)) => div()
                .relative()
                .w_full()
                .px(px(24.))
                .py(px(4.))
                .text_size(px(12.))
                .line_height(px(20.))
                .text_color(paint.on_surface_variant)
                .says(cx.text_with("chat.replies", &[("count", (*count).into())]))
                .named(format!("thread-count {count}"))
                .into_any_element(),
            Some(Row::Unshared) => div()
                .w_full()
                .px(px(24.))
                .py(px(8.))
                .text_center()
                .text_size(px(12.))
                .line_height(px(20.))
                .text_color(paint.on_surface_variant)
                .says(cx.text("chat.rootNotShared"))
                .into_any_element(),
            Some(Row::New) => {
                let line = row()
                    .w_full()
                    .relative()
                    .gap(px(12.))
                    .px(px(24.))
                    .pt(px(12.))
                    .pb(px(4.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(ows_ui::MEDIUM)
                    .text_color(paint.primary)
                    .child(line(paint.primary))
                    .says(cx.text("chat.unread"))
                    .child(line(paint.primary))
                    .named("new-line");
                // It stands over the words of the messages, not over their pictures.
                let layout = self.layout();
                let catchup = self.catchup.as_ref().map(|(catchup, _)| {
                    div()
                        .ps(px(layout.words()))
                        .pe(px(layout.edge))
                        .child(catchup.clone())
                });
                column()
                    .w_full()
                    .child(line)
                    .children(catchup)
                    .into_any_element()
            }
            Some(Row::Post { id, headed }) => match self.post(id) {
                Some(post) => message::draw(self, post, *headed, window, cx),
                None => div().into_any_element(),
            },
            Some(Row::Unsent(id)) => match self.unsent.iter().find(|unsent| unsent.id == *id) {
                Some(unsent) => message::draw_unsent(self, unsent, window, cx),
                None => div().into_any_element(),
            },
            None => div().into_any_element(),
        }
    }
}

impl Render for Timeline {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // What arrives while the end is in sight is read as it is drawn.
        self.mark_read(window, cx);
        let body = match &self.state {
            Loaded::Waiting => waiting_rows(6).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, window, cx| {
                    this.state = Loaded::Waiting;
                    this.read(None, window, cx);
                });
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(()) if self.rows.is_empty() => {
                let (title, lead) = if self.room.kind() == "self" {
                    let title = self.room.name(cx);
                    (title, Some(cx.text("chat.self.empty")))
                } else {
                    (cx.text("chat.noMessagesYet"), None)
                };
                empty("comment", title, lead, cx).into_any_element()
            }
            Loaded::Ready(()) => list(self.list.clone(), cx.processor(Self::line))
                .size_full()
                // The last message has room before the field. What is higher goes under the head and the field softly.
                .pt(px(8.))
                .pb(px(12.))
                .into_any_element(),
        };
        let back = self.is_away().then(|| {
            let paint = cx.paint();
            // In the middle: at the side it would cover what one can do with the last message in sight.
            let floor = row()
                .absolute()
                .at_start()
                .at_end()
                .bottom(px(12.))
                .justify_center();
            // In a narrow thread the tools of the message below would open under it, and take the click as well.
            let place = div().relative().occlude();
            let place = place.rounded_full().shadow(lifted());
            let go = cx.listener(|this, _, window, cx| this.latest(window, cx));
            let missed = self.missed(cx);
            if missed == 0 {
                let latest = icon_button("latest", "arrow_downward", cx.text("chat.latest"));
                let latest = latest.on_click(go).named("latest");
                let place = place.p(px(2.)).bg(paint.surface);
                return floor.child(place.child(latest));
            }
            // What came meanwhile is told of where one goes to it.
            let count = cx.text_with("chat.unreadMessages", &[("count", missed.into())]);
            let latest = Button::new("latest")
                .primary()
                .rounded(px(16.))
                .icon(symbol("arrow_downward").size(px(16.)))
                .label(count)
                .on_click(go);
            let place = place.child(latest.named("latest"));
            floor.child(place.named(format!("missed {missed}")))
        });
        let ground = cx.paint().surface;
        // The ground comes a little way over what is cut off, and lets it through softly: nothing touches the head's line.
        let edge = |angle: f32| {
            div()
                .absolute()
                .at_start()
                .at_end()
                .h(px(20.))
                .bg(linear_gradient(
                    angle,
                    linear_color_stop(ground, 0.35),
                    linear_color_stop(ground.opacity(0.), 1.),
                ))
        };
        // What waits runs along the head's line itself.
        let edges = matches!(self.state, Loaded::Ready(()))
            .then(|| [edge(180.).top_0(), edge(0.).bottom_0()]);
        // Told before the list lays out its rows, which come after it.
        let wide = self.wide.clone();
        let measure = canvas(
            move |place, _, _| wide.set(place.size.width),
            |_, _, _, _| {},
        );
        let draft = self.draft_waits(cx).map(|draft| {
            let place = div().absolute().top(px(8.)).ends_at(px(24.));
            place.child(draft)
        });
        column()
            .size_full()
            .min_w_0()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(measure.absolute().size_full())
                    .child(body)
                    .children(edges.into_iter().flatten())
                    .children(draft)
                    .children(back)
                    .named("timeline"),
            )
            .child(
                // The field stands in the messages' column.
                row().w_full().flex_none().justify_center().child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .max_w(MOST)
                        .px(px(if self.thread.is_some() { 16. } else { 24. }))
                        .child(self.composer.clone()),
                ),
            )
            .children(self.held_view())
    }
}

fn told_task(_: String, window: &mut Window, cx: &mut App) {
    toast(cx.text("chat.addedToTasks"), window, cx);
}
