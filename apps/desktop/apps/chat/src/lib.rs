//! Chat: conversations on the left, the one that is open on the right. The page's app is `modules/chat/client`.

mod access;
mod actions;
mod agent;
mod answers;
mod apps;
mod arrange;
mod ask;
mod at_work;
mod attach;
mod banner;
mod board;
mod book;
mod calls;
mod capture;
mod card;
mod catchup;
mod columns;
mod composer;
mod dated;
mod desk;
mod draft;
mod drive;
mod emoji;
mod enclose;
mod evidence;
mod faces;
mod feeds;
mod form;
mod format;
mod forward;
mod forwarding;
mod found;
mod frame;
mod given;
mod head;
mod home;
mod invitation;
mod kinds;
mod links;
mod looks;
mod manage;
mod markdown;
mod marks;
mod mention;
mod menus;
mod message;
mod moving;
mod new;
mod notice;
mod panel;
mod picker;
mod place;
mod pointing;
mod poll;
mod presentation;
mod proposal;
mod receipts;
mod resource;
mod rich;
mod rows;
mod run;
mod secretary;
mod sections;
mod sending;
mod settings;
mod side;
mod stickers;
mod style;
mod style_panel;
mod survey;
mod task_card;
mod tasks;
mod text;
mod thread;
mod timeline;
mod told;
mod translate;
mod tray;
mod vanish;
mod viewer;
mod wire;

use book::Book;
use columns::{Columns, LEAST, PANE, Taken};
pub use composer::HtmlClipboard;
use feeds::{Counts, Feed};
use forwarding::Rules;
use found::{Found, Of};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Pixels, Render, SharedString, Styled, Subscription, Window, canvas, div, px,
};
use home::Home;
use menus::Popped;
use ows_api::chat;
use ows_ui::{
    Calls, Entry, Loaded, Named, Page, Paints, Route, SettingsPart, Sides, Words,
    apart::{Kind, Pressed, open_apart},
    count::{Count, count},
    edge::Limits,
    inside,
    mention::Notice,
    open, page,
    parts::{column, empty, failed, heading, icon_button, main_head, quiet, row, waiting},
    workspace::{Neighbor, Opened},
};
use panel::{Panel, Tool};
use place::{Group, Place, RoomPlace};
use run::Run;
use std::{cell::Cell, rc::Rc};
use timeline::Timeline;
pub use tray::UnreadPanel;
use wire::{GetRoom, Room};

pub fn entry() -> Entry {
    ows_ui::texts::add(
        include_str!("../texts/en.json"),
        include_str!("../texts/zh-CN.json"),
    );
    ows_ui::workspace::over(capture::dock::view);
    ows_ui::announce::tells(told::TELLS);
    count(Count {
        app: "chat",
        ask: |api| {
            let unread = api.call::<chat::UnreadGet>(&chat::UnreadGetInput::default())?;
            Ok(usize::try_from(unread.conversations).unwrap_or(0))
        },
        changes: &["chat."],
    });
    ows_ui::desk::offer(&[ows_ui::desk::Widget {
        id: "chat.messages",
        app: "chat",
        icon: "chat",
        color: 0x188038ff,
        label: "chat.widget.messages.label",
        about: "chat.widget.messages.description",
        view: ows_ui::tile!(desk::Messages),
    }]);
    Entry {
        id: "chat",
        name: "chat.name",
        module: "chat",
        routes: &["chat"],
        pinned: true,
        page: page!(Chat),
    }
}

/// The page of the client's settings that is about messages.
pub fn settings() -> SettingsPart {
    style_panel::part()
}

pub struct Chat {
    apart: bool,
    /// A file is open at the right of the conversation, which has so much room then and stands without the lists.
    with: Option<Pixels>,
    book: Entity<Book>,
    /// What is open: a conversation, what an app told, or nothing.
    place: Place,
    /// What the list beside it is of, and where one goes back to from a list that is only passed through.
    group: Group,
    from: Group,
    /// The conversations of the group.
    home: Entity<Home>,
    /// The last list of what was found. It is kept, so that coming back to it finds it as it was.
    found: Option<Entity<Found>>,
    /// What another app told, where that is open, and how much of it is unread.
    feed: Option<Entity<Feed>>,
    /// The conversation with the person's own agent, which the assistant's app draws.
    own: Option<Box<dyn Opened>>,
    /// What an agent was asked, where that is open in the place of the conversation.
    run: Option<Entity<Run>>,
    counts: Entity<Counts>,
    room: Loaded<Entity<Timeline>>,
    /// The thread that is open beside the conversation, by the message it began with.
    thread: Option<(String, Entity<Timeline>)>,
    /// What else is open beside the conversation.
    tool: Option<Tool>,
    panel: Option<Entity<Panel>>,
    /// The panel takes the conversation's place, too.
    wide: bool,
    menu: Option<Popped>,
    /// The conversation that a press in a list has just opened, and where the person was before.
    pressed: Option<Pressed<String>>,
    /// What is dragged is a conversation.
    holds_room: bool,
    /// The next way Home only leaves the conversation: the list stays.
    leaves: bool,
    /// A call is being started.
    calling: bool,
    /// How the columns stand, what they take of the room now, and how much room there is.
    columns: Columns,
    taken: Taken,
    /// How wide what stands beside the conversation is, and how wide it can be drawn.
    aside: (Pixels, Limits),
    room_for: Rc<Cell<Pixels>>,
    /// The groups lie over the list, where there is no room for them.
    over: bool,
    focus: gpui::FocusHandle,
    _follows: Vec<Subscription>,
    /// What a link led to that is not there any more, in words.
    gone: Option<SharedString>,
    /// What is forwarded from the open space by itself, and into it.
    rules: Option<Entity<Rules>>,
    /// Hears what becomes of the open conversation.
    _kept_up: Option<Subscription>,
    /// Says who is about to be told that they were mentioned in it.
    mentions: Option<Entity<Notice>>,
}

impl Chat {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::make(false, window, cx)
    }
    /// `apart` is one conversation in a window of its own, without the lists around it.
    fn make(apart: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        format::keys(cx);
        // The input component otherwise consumes indent and extra-cursor shortcuts before
        // the conversation can receive them. Only take these keys in this Chat view.
        use ows_ui::shortcuts::Key;
        let focus = cx.focus_handle();
        let inside = focus.clone();
        let view = cx.weak_entity();
        let navigation = [
            Key::Previous,
            Key::Next,
            Key::PreviousUnread,
            Key::NextUnread,
            Key::Back,
            Key::Forward,
        ]
        .map(|key| {
            (
                key,
                gpui::Keystroke::parse(key.binding()).expect("chat shortcut"),
            )
        });
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if !inside.contains_focused(window, cx) {
                return;
            }
            let Some(&(key, _)) = navigation.iter().find(|(_, stroke)| {
                stroke.key == event.keystroke.key && stroke.modifiers == event.keystroke.modifiers
            }) else {
                return;
            };
            if matches!(key, Key::Back | Key::Forward) {
                window.dispatch_action(Box::new(key), cx);
            } else {
                let _ = view.update(cx, |chat, cx| {
                    let from = match &chat.place {
                        Place::Room(place) => Some(place.room.as_str()),
                        _ => None,
                    };
                    let previous = matches!(key, Key::Previous | Key::PreviousUnread);
                    let unread = matches!(key, Key::PreviousUnread | Key::NextUnread);
                    if let Some(id) = chat.book.read(cx).neighbor(from, previous, unread) {
                        open(RoomPlace::of(id).route(), window, cx);
                    }
                });
            }
            window.prevent_default();
            cx.stop_propagation();
        });
        let book = Book::shared(cx);
        let home = cx.new(|cx| Home::new(book.clone(), !apart, cx));
        let follows = cx.observe(&book, Self::keep_group);
        let counts = cx.new(Counts::new);
        let counted = cx.observe(&counts, |_, _, cx| cx.notify());
        let did = cx.subscribe_in(&home, window, |this, _, did: &home::Did, window, cx| {
            use home::Did;
            match did {
                Did::Asked { room, at } => this.room_menu(room, *at, window, cx),
                Did::Chosen { room, route } => this.press_room(room, route.clone(), window, cx),
                Did::Threads(room) => this.browse_threads(room, window, cx),
                Did::Held => this.holds_room = true,
            }
        });
        let columns = Columns::kept(cx);
        Self {
            apart,
            with: None,
            book,
            place: Place::Home,
            group: Group::Home,
            from: Group::Home,
            home,
            found: None,
            feed: None,
            run: None,
            counts,
            room: Loaded::Waiting,
            thread: None,
            tool: None,
            panel: None,
            wide: false,
            menu: None,
            pressed: None,
            own: None,
            holds_room: false,
            leaves: false,
            calling: false,
            columns,
            taken: columns.take(px(0.), LEAST),
            aside: columns.pane(px(0.)),
            room_for: Rc::default(),
            over: false,
            focus,
            _follows: vec![follows, did, counted, keys],
            gone: None,
            rules: None,
            _kept_up: None,
            mentions: None,
        }
    }
    /// A section that was taken away has no list any more.
    fn keep_group(&mut self, book: Entity<Book>, cx: &mut Context<Self>) {
        if let Group::Section(id) = &self.group
            && !matches!(id.as_str(), "direct" | "spaces")
            && !book.read(cx).sections.iter().any(|own| own.id == *id)
        {
            self.group = Group::Home;
            self.home.update(cx, |home, cx| home.turn(None, cx));
        }
        cx.notify();
    }
    /// Closes the conversation and stays in the list.
    fn leave(&mut self, window: &mut Window, cx: &mut App) {
        self.leaves = true;
        open(Place::Home.route(), window, cx);
    }

    /// Shows the list an address is of.
    fn show_list(
        &mut self,
        group: Group,
        place: &Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.group != group {
            self.turn_to(group, window, cx);
        }
        if matches!(place, Place::Home | Place::Threads) {
            let threads = *place == Place::Threads;
            self.home
                .update(cx, |home, cx| home.show_threads(threads, cx));
        }
        self.find(place, window, cx);
    }
    /// Reads what a list shows that is no list of conversations. The one that is there already stays as it is.
    fn find(&mut self, place: &Place, window: &mut Window, cx: &mut Context<Self>) {
        let Some(of) = Of::place(place) else { return };
        let kept = self.found.as_ref();
        if !kept.is_some_and(|found| found.read(cx).of == of) {
            let book = self.book.clone();
            self.found = Some(cx.new(|cx| Found::new(book, of, window, cx)));
        }
        cx.notify();
    }

    /// Opens a conversation in a window of its own, and closes it here.
    fn take_out(&mut self, room: &str, window: &mut Window, cx: &mut Context<Self>) {
        let page = |window: &mut Window, cx: &mut App| -> Box<dyn Opened> {
            Box::new(cx.new(|cx| Self::make(true, window, cx)))
        };
        let name = self.book.read(cx).room(room).map(|room| room.name(cx));
        let (place, kind) = (RoomPlace::of(room).route(), Kind::CONVERSATION);
        open_apart(place, name.unwrap_or_default(), kind, page, window, cx);
        if matches!(&self.place, Place::Room(one) if one.room == room) {
            self.leave(window, cx);
        }
    }
    /// A conversation was pressed in a list. It opens here, and a second press takes it into its own window.
    fn press_room(&mut self, room: &str, to: Route, window: &mut Window, cx: &mut Context<Self>) {
        self.pressed = Some(Pressed::now(room.to_owned()));
        open(to, window, cx);
    }

    /// Goes on in a place that is known better now than its address says.
    fn stand_at(&mut self, place: RoomPlace, cx: &mut Context<Self>) {
        self.home.update(cx, |home, cx| {
            home.open = Some((place.room.clone(), place.thread.clone()));
            cx.notify();
        });
        self.place = Place::Room(place);
    }

    /// Whether this is still where the person is: they may have gone on while something was read.
    fn is_at(&self, place: &RoomPlace) -> bool {
        matches!(&self.place, Place::Room(now) if now.room == place.room)
    }

    fn open_room(&mut self, place: RoomPlace, window: &mut Window, cx: &mut Context<Self>) {
        self.room = Loaded::Waiting;
        self.thread = None;
        self.panel = None;
        self.follow_link(place, window, cx, Self::read_room);
    }
    fn read_room(&mut self, place: RoomPlace, window: &mut Window, cx: &mut Context<Self>) {
        let input = chat::ConversationGetInput {
            conversation: place.room.clone(),
            omit_preview: Some(true),
            ..Default::default()
        };
        cx.call_in::<GetRoom>(window, input, move |this, answer, window, cx| {
            if !this.is_at(&place) {
                return;
            }
            match answer {
                Ok(room) => {
                    let message = place.message.clone().filter(|_| place.thread.is_none());
                    let (book, ask) = (this.book.clone(), place.ask.clone());
                    let timeline = |cx: &mut Context<Timeline>| {
                        Timeline::new(book, room, None, message, window, cx)
                    };
                    let timeline = cx.new(timeline);
                    if let Some(agent) = ask {
                        ask::open(&timeline.read(cx).room.clone(), &agent, window, cx);
                    }
                    this._kept_up = Some(cx.observe(&timeline, Self::keep_panel_up));
                    let space = timeline.read(cx).room.is_space();
                    this.mentions = Some(cx.new(|cx| {
                        let notice = Notice::new("chat", window, cx);
                        notice.of("chat.conversation", &place.room).delivered()
                    }));
                    this.rules = space.then(|| {
                        let rules = cx.new(|cx| Rules::new(place.room.clone(), cx));
                        cx.observe(&rules, |_, _, cx| cx.notify()).detach();
                        rules
                    });
                    this.room = Loaded::Ready(timeline);
                    this.open_thread(&place, window, cx);
                    this.use_tool(this.tool, window, cx);
                }
                Err(error) => this.room = Loaded::Failed(error),
            }
            cx.notify();
        });
    }
    /// Goes to another place in the conversation that is open.
    fn go_on(&mut self, place: RoomPlace, window: &mut Window, cx: &mut Context<Self>) {
        if let (Loaded::Ready(timeline), None, Some(message)) =
            (&self.room, &place.thread, &place.message)
        {
            timeline.update(cx, |timeline, cx| timeline.jump(message, window, cx));
        }
        self.open_thread(&place, window, cx);
        cx.notify();
    }

    /// What stands beside a conversation shows it as it is now.
    fn keep_panel_up(&mut self, timeline: Entity<Timeline>, cx: &mut Context<Self>) {
        let Some(panel) = self.panel.clone() else {
            return;
        };
        let room = &timeline.read(cx).room;
        if panel.read(cx).room != *room {
            let room = room.clone();
            panel.update(cx, |panel, cx| {
                panel.room = room;
                cx.notify();
            });
        }
    }

    /// Reads the open conversation from the beginning.
    fn open_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Place::Room(place) = self.place.clone() {
            self.open_room(place, window, cx);
        }
    }

    /// Shows the thread a place names, or none.
    fn open_thread(&mut self, place: &RoomPlace, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(thread), Loaded::Ready(room)) = (&place.thread, &self.room) else {
            self.thread = None;
            return;
        };
        if let Some((open, timeline)) = &self.thread
            && open == thread
        {
            if let Some(message) = &place.message {
                timeline.update(cx, |timeline, cx| timeline.jump(message, window, cx));
            }
            return;
        }
        let (book, room) = (self.book.clone(), room.read(cx).room.clone());
        let (root, message) = (Some(thread.clone()), place.message.clone());
        let timeline = cx.new(|cx| Timeline::new(book, room, root, message, window, cx));
        self.thread = Some((thread.clone(), timeline));
    }

    /// Opens something beside the conversation, or closes it.
    fn use_tool(&mut self, tool: Option<Tool>, window: &mut Window, cx: &mut Context<Self>) {
        self.tool = tool;
        self.panel = None;
        self.wide &= tool.is_some();
        if let (Some(tool), Some(room)) = (tool, self.shown_room(cx)) {
            let book = self.book.clone();
            let panel = cx.new(|cx| Panel::new(book, room, tool, window, cx));
            self.panel = Some(panel);
            // Both stand in the same place, and what was asked for last is what is wanted.
            if self.thread.is_some()
                && let Place::Room(place) = &self.place
            {
                open(RoomPlace::of(&place.room).route(), window, cx);
            }
        }
        cx.notify();
    }
    /// Shows the threads of a conversation.
    fn browse_threads(&mut self, room: &str, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(&self.place, Place::Room(place) if place.room == room) {
            self.use_tool(Some(Tool::Threads), window, cx);
        } else {
            self.tool = Some(Tool::Threads);
            open(RoomPlace::of(room).route(), window, cx);
        }
    }

    /// The conversation that is open, with what the list knows of how the person keeps it.
    fn shown_room(&self, cx: &App) -> Option<Room> {
        let mut room = self.room.ready()?.read(cx).room.clone();
        if let Some(kept) = self.book.read(cx).room(&room.id) {
            room.0.starred = kept.starred;
            room.0.pinned_at = kept.pinned_at;
            room.0.muted = kept.0.muted;
            room.0.notify = kept.0.notify.clone();
            room.0.conversation_paused_until = kept.conversation_paused_until;
            room.0.blocked_by_me = kept.blocked_by_me;
        }
        Some(room)
    }

    /// How the width of the window is shared now.
    fn shares(&mut self, window: &Window, cx: &App) -> Shares {
        let whole = match self.room_for.get() {
            Pixels::ZERO => ows_ui::frame::inner(window).size.width,
            measured => measured,
        };
        let talks = matches!(&self.place, Place::Room(place) if place.task.is_none());
        let beside = talks && (self.thread.is_some() || self.panel.is_some());
        let lists = !self.apart && self.with.is_none();
        // What stands beside the conversation has its room, too, before the lists have theirs.
        let rest = if beside { LEAST + px(PANE) } else { LEAST };
        self.taken = self.columns.take(whole, rest);
        let free = match self.with {
            Some(room) => room,
            None if lists => whole - self.taken.groups.unwrap_or_default() - self.taken.list,
            None => whole,
        };
        self.aside = self.columns.pane(free);
        let pane = self.aside.0;
        let left = if beside { free - pane } else { free };
        // Exactly enough is enough, however the parts of a pixel add up.
        let little = left < LEAST - px(1.);
        // The name of the space's agent stands beside the buttons, too.
        let open = self.room.ready();
        let agent = open.is_some_and(|open| open.read(cx).room.agent.is_some());
        Shares {
            pane,
            covers: beside && (little || (self.wide && self.thread.is_none())),
            little,
            narrow: left < px(if agent { 660. } else { 520. }),
        }
    }

    /// What stands to the right of the conversation, or in its place: a thread, or one of its tools.
    fn pane(&self, shares: &Shares, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Place::Room(place) = &self.place else {
            return None;
        };
        if place.task.is_some() {
            return None;
        }
        let pane = column().relative().h_full();
        let pane = if shares.covers {
            pane.flex_1().min_w_0()
        } else {
            let line = cx.paint().outline_variant;
            pane.w(shares.pane)
                .flex_none()
                .border_s_1()
                .border_color(line)
        };
        let (_, limits) = self.aside;
        let moves = !shares.covers && limits.most > limits.least;
        let grip = moves.then(|| self.pane_grip(cx));
        let body = |view: AnyElement| div().flex_1().min_h_0().child(view);
        if let Some((_, timeline)) = &self.thread {
            let back = RoomPlace::of(&place.room);
            let close = icon_button("close-thread", "close", cx.text("chat.closeThread"))
                .on_click(move |_, window, cx| open(back.route(), window, cx))
                .named("close-thread");
            let name = timeline.read(cx).room.name(cx);
            let tools = timeline.update(cx, |timeline, cx| timeline.thread_tools(cx));
            let title = column()
                .flex_1()
                .min_w_0()
                .child(heading(cx.text("chat.thread")).line_height(px(20.)))
                .child(quiet(name, cx).line_height(px(16.)).truncate());
            let head = main_head(cx).child(title).children(tools).child(close);
            let body = body(timeline.clone().into_any_element());
            return Some(
                pane.child(head)
                    .child(body)
                    .children(grip)
                    .named("thread")
                    .into_any_element(),
            );
        }
        let panel = self.panel.as_ref()?;
        let close = icon_button("close-panel", "close", cx.text("chat.close"))
            .on_click(cx.listener(|this, _, window, cx| this.use_tool(None, window, cx)))
            .named("close-panel");
        let title = heading(cx.text(panel.read(cx).tool.label())).flex_1();
        let wide = self.wide;
        let grow = (!shares.little).then(|| {
            let (icon, label) = if wide {
                ("fullscreen_exit", "chat.panel.restore")
            } else {
                ("fullscreen", "chat.panel.expand")
            };
            icon_button("grow-panel", icon, cx.text(label))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.wide = !this.wide;
                    cx.notify();
                }))
                .named("grow-panel")
        });
        let head = main_head(cx);
        let head = head.child(title).children(grow).child(close);
        let body = body(panel.clone().into_any_element());
        Some(
            pane.child(head)
                .child(body)
                .children(grip)
                .named("panel")
                .into_any_element(),
        )
    }

    fn nothing_open(cx: &App) -> AnyElement {
        let (title, lead) = ("chat.noConversationOpen", "chat.noConversationHint");
        empty("comment", cx.text(title), Some(cx.text(lead)), cx).into_any_element()
    }

    fn main(&self, shares: &Shares, cx: &mut Context<Self>) -> AnyElement {
        let place = match &self.place {
            Place::App(_) => {
                let feed = self.feed.clone().map(|feed| feed.into_any_element());
                return feed.unwrap_or_else(|| Self::nothing_open(cx));
            }
            Place::Agent(_) => {
                let own = self.own.as_ref().map(|own| own.view().into_any_element());
                return own.unwrap_or_else(|| Self::nothing_open(cx));
            }
            Place::Room(place) => place,
            _ => return Self::nothing_open(cx),
        };
        match &self.room {
            _ if place.task.is_some() => {
                let run = self.run.clone().map(|run| run.into_any_element());
                run.unwrap_or_else(|| Self::nothing_open(cx))
            }
            Loaded::Waiting => waiting(cx).into_any_element(),
            Loaded::Failed(error) => {
                let again = cx.listener(|this, _, window, cx| this.open_again(window, cx));
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(timeline) => {
                let mut unsent = timeline.read(cx).unsent.len();
                if let Some((_, thread)) = &self.thread {
                    unsent += thread.read(cx).unsent.len();
                }
                let above = self.shown_room(cx).map(|room| {
                    // A window of its own has it in its bar.
                    let head = (!self.apart).then(|| self.head(&room, shares.narrow, cx));
                    let banners = self.banners(&room, unsent, cx);
                    column().flex_none().children(head).children(banners)
                });
                column()
                    .size_full()
                    .min_w_0()
                    .children(above)
                    .child(div().flex_1().min_h_0().child(timeline.clone()))
                    .into_any_element()
            }
        }
    }
}

/// How the width of the window is shared.
struct Shares {
    /// What stands on the right takes this much,
    pane: Pixels,
    /// or the conversation's place, where there is no room for both.
    covers: bool,
    little: bool,
    /// The conversation has too little room for all of its buttons.
    narrow: bool,
}

impl Page for Chat {
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_conversation(window, cx);
    }

    fn go(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
        match route.get("create") {
            Some("conversation") => self.new_conversation(window, cx),
            Some("space") => self.new_space(window, cx),
            _ => {}
        }
        let place = Place::read(route);
        let members = route.get("manage") == Some("members");
        if members {
            self.tool = Some(Tool::Members);
        }
        let leaves = std::mem::take(&mut self.leaves);
        if let Some(group) = Group::of(&place) {
            if !(leaves && place == Place::Home) {
                self.show_list(group, &place, window, cx);
            }
            // Any other list than Home is looked through beside what is open, and the address stays with that: whoever
            // asks where the person is gets the conversation they still see.
            if place != Place::Home {
                if let Place::Room(still) = &self.place {
                    open(still.route(), window, cx);
                }
                return;
            }
        }
        if matches!(place, Place::Agent(_)) {
            let own = self.own.take();
            let own = own.or_else(|| Some(inside::page("chat", "agent")?(window, cx)));
            if let Some(own) = &own {
                own.go(&place.route(), window, cx);
            }
            self.own = own;
        }
        if place == self.place {
            return;
        }
        let before = std::mem::replace(&mut self.place, place.clone());
        if !matches!(place, Place::Room(_)) {
            self.mentions = None;
        }
        let with_agent = matches!(place, Place::Agent(_));
        if let Some(own) = &self.own
            && with_agent != matches!(before, Place::Agent(_))
        {
            own.shown(with_agent, window, cx);
        }
        let open_now = match &place {
            Place::Room(place) => Some((place.room.clone(), place.thread.clone())),
            _ => None,
        };
        self.home.update(cx, |home, cx| {
            home.open = open_now;
            home.with_agent = with_agent;
            cx.notify();
        });
        if let Place::App(app) = &place {
            let app = app.clone();
            self.feed = Some(cx.new(|cx| Feed::new(app, cx)));
        }
        if let Place::Room(place) = place {
            let task = place.task.clone();
            let kept = self.run.take().zip(task.as_deref());
            let kept = kept.filter(|(run, task)| run.read(cx).is_of(task));
            let kept = kept.map(|(run, _)| run);
            self.run = kept.or_else(|| {
                let task = task.clone()?;
                Some(cx.new(|cx| Run::new(&place, task, window, cx)))
            });
            // Another place in the conversation that is open leaves the conversation as it is.
            let here = matches!(&before, Place::Room(before) if before.room == place.room);
            if here && task.is_some() {
                return cx.notify();
            }
            if !here && !members && self.tool != Some(Tool::Threads) {
                self.tool = None;
            }
            match &self.room {
                Loaded::Ready(timeline) if here => {
                    if let Some(agent) = &place.ask {
                        ask::open(&timeline.read(cx).room.clone(), agent, window, cx);
                    }
                    self.follow_link(place, window, cx, Self::go_on);
                }
                _ => self.open_room(place, window, cx),
            }
        }
        cx.notify();
    }
    fn waiting(&self, cx: &App) -> Option<usize> {
        self.book.read(cx).waiting()
    }
    fn next_waiting(&self, cx: &App) -> Option<Route> {
        let open = match &self.place {
            Place::Room(place) => Some(place.room.as_str()),
            _ => None,
        };
        let next = self.book.read(cx).next_waiting(open)?;
        let place = RoomPlace {
            room: next.to_owned(),
            ..Default::default()
        };
        Some(place.route())
    }
    fn shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if shown && !self.focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
        if let (Place::Agent(_), Some(own)) = (&self.place, &self.own) {
            own.shown(shown, window, cx);
        }
    }
    fn title(&self, cx: &App) -> Option<SharedString> {
        self.shown_room(cx).map(|room| room.name(cx))
    }
    fn bar(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.window_head(cx)
    }
    /// People go on talking about the file that is open.
    fn beside(
        &mut self,
        other: Option<Neighbor>,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Limits)> {
        let other = other.filter(|_| matches!(self.place, Place::Room(_) | Place::Agent(_)));
        let stands = other.map(|other| {
            let usual = (other.room * 0.34).clamp(px(320.), px(440.));
            other.leaves(usual, 320., 800.)
        });
        let with = stands.map(|(wide, _)| wide);
        if self.with != with {
            self.with = with;
            cx.notify();
        }
        stands
    }
    fn keeps(&self, route: &Route) -> bool {
        matches!(Place::read(route), Place::Room(_) | Place::Agent(_))
    }
}

impl Render for Chat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shares = self.shares(window, cx);
        let lists = !self.apart && self.with.is_none();
        let main = (!shares.covers).then(|| {
            let main = self.main(&shares, cx);
            div().flex_1().min_w_0().h_full().child(main)
        });
        let open = row()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_start()
            .children(main)
            .children(self.pane(&shares, cx));
        let open = if lists {
            self.beside_lists(open, self.taken, cx)
        } else {
            open.into_any_element()
        };
        // How the room is shared depends on how much the shell leaves, which is known once it was drawn.
        let (known, view) = (self.room_for.clone(), cx.entity().downgrade());
        let measure = canvas(
            move |place, _, cx| {
                if known.replace(place.size.width) != place.size.width {
                    let view = view.clone();
                    cx.defer(move |cx| {
                        let _ = view.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        );
        Self::with_grips(row(), cx)
            .key_context("Chat")
            .track_focus(&self.focus)
            .when(
                self.shown_room(cx)
                    .is_some_and(|room| room.kind() != "ephemeral"),
                |chat| {
                    chat.on_action(cx.listener(
                        |this, _: &ows_ui::shortcuts::FindText, window, cx| {
                            this.search_room(window, cx)
                        },
                    ))
                },
            )
            .relative()
            .capture_any_mouse_down(cx.listener(|this, press, window, cx| {
                if let Some(room) = Pressed::again(&mut this.pressed, press) {
                    cx.stop_propagation();
                    this.take_out(&room, window, cx);
                }
            }))
            .items_start()
            .size_full()
            .child(measure.absolute().size_full())
            .child(open)
            .children(self.menu.as_ref().map(Popped::draw))
    }
}

#[cfg(test)]
mod tests {
    /// What begins like the id of a text and is none, apart from the capabilities the client calls: names the server
    /// gives, and names under which something is kept.
    const NO_TEXTS: [&str; 14] = [
        "chat.agent.decision",
        "chat.agent.welcome",
        "chat.columns",
        "chat.externalMessaging",
        "chat.externalSpaces",
        "chat.groups",
        "chat.join.admit",
        "chat.message",
        "chat.messages",
        "chat.secretary.prepare",
        "chat.secretary.question",
        "chat.sectionPlaces",
        "chat.voice",
        "chat.voiceMode",
    ];

    /// The code of a folder and of those in it.
    fn read(folder: &std::path::Path, code: &mut Vec<String>) {
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.is_dir() {
                read(&path, code);
            } else {
                code.push(std::fs::read_to_string(path).unwrap());
            }
        }
    }

    #[test]
    fn every_text_is_there_in_both_languages() {
        let mut code = vec![];
        read(
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")),
            &mut code,
        );
        let called = include_str!("../../../api/used/chat.txt").lines();
        for word in called.chain(NO_TEXTS) {
            for code in &mut code {
                *code = code.replace(&format!("\"{word}\""), "\"\"");
            }
        }
        let code: Vec<&str> = code.iter().map(String::as_str).collect();
        ows_ui::texts::check(
            include_str!("../texts/en.json"),
            include_str!("../texts/zh-CN.json"),
            &code,
            &["chat."],
        );
    }

    /// The texts whose ids the code puts together while it runs: how each begins, and all that can follow. The rest
    /// comes from the code's own lists and from what the contracts of the server allow.
    const PUT_TOGETHER: &[(&str, &str)] = &[
        (
            "chat.approvalCard.status.",
            "pending returned approved declined withdrawn expired",
        ),
        (
            "chat.",
            "edit.expiredMinutes edit.expiredHours edit.expiredDays recall.expiredMinutes recall.expiredHours recall.expiredDays delete.expiredMinutes delete.expiredHours delete.expiredDays",
        ),
        (
            "chat.call.",
            "calling incoming active ended missed noAnswer declined cancelled",
        ),
        ("chat.card.role.", "viewer commenter editor manager"),
        (
            "chat.cardAccess.",
            "space.viewer space.commenter space.editor direct.viewer direct.commenter direct.editor group.viewer group.commenter group.editor",
        ),
        ("chat.cardAccess.can.", "viewer commenter editor"),
        ("chat.color.", "black red blue green yellow grey"),
        (
            "chat.desk.sample.",
            "maya mayaText team teamText lin linText design designText li liText them1 them2 them3 me1",
        ),
        ("chat.digest.", "off daily weekly posted private"),
        ("chat.digest.goes.", "posted private"),
        ("chat.digest.is.", "daily weekly"),
        ("chat.digest.kind.", "question decision action file"),
        (
            "chat.emoji.",
            "faces people nature food travel activities objects symbols flags",
        ),
        ("chat.forward.", "sent queued refused"),
        (
            "chat.forward.refusal.",
            "encrypted guest platform policy unavailable copyPolicy copyUnsupported copyUnavailable textLimit",
        ),
        ("chat.history.", "none last all"),
        (
            "chat.kind.",
            "doc smartdoc sheet slide pdf board base form site event meeting message task upload folder",
        ),
        (
            "chat.language.",
            "ar de en es fr hi id it ja ko nl pl pt ru th tr uk vi zh",
        ),
        (
            "chat.meeting.state.",
            "proposed scheduled completed cancelled",
        ),
        ("chat.notify.", "on all default none"),
        ("chat.poll.state.", "open closed"),
        ("chat.role.", "viewer commenter editor"),
        ("chat.rules.state.", "active paused stopped"),
        (
            "chat.rules.why.",
            "targetRemoved connectionOff encrypted guests policy other",
        ),
        ("chat.searchType.", "all text image video link file"),
        ("chat.shared.", "viewer editor"),
        ("chat.threadFilter.", "all awaitingReply mentions"),
        (
            "chat.spaceAgent.act.",
            "chat_agent_decision chat_agent_welcome chat_conversation_update chat_join_admit chat_member_remove chat_message_pin chat_message_unpin",
        ),
        (
            "chat.spaceAgent.duty.",
            "answering welcoming housekeeping todos polls standups summaries meetings",
        ),
        ("chat.spaceAgent.mode.", "managed mentioned"),
        (
            "chat.spaceMemory.category.",
            "decision action_item parked preference rule faq contact open_item note",
        ),
        (
            "chat.task.",
            "queued running waiting_for_input completed failed cancelled",
        ),
        ("chat.task.kept.", "audience files"),
        (
            "chat.why.",
            "adminsOnly agentEncrypted agentsNotInstalled callsOff departed direct directUnavailable encrypted ephemeral ephemeralEnded ephemeralOff externalMessagingOff externalSpacesOff fileSharingExternalOff fileSharingOff groupManagers guest guestsNobody guestsOff historyLocked later managers noGuests notEphemeral notGroupOrSpace notSpace owners self spaceNoGuests thirdPartyAppsOff voiceMessagesOff",
        ),
        (
            "chat.files.",
            "any doc sheet slide smartdoc pdf image video",
        ),
    ];

    #[test]
    fn every_text_that_is_put_together_is_there() {
        let texts: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(include_str!("../texts/en.json")).unwrap();
        for (begins, all) in PUT_TOGETHER {
            for follows in all.split_whitespace() {
                let id = format!("{begins}{follows}");
                assert!(texts.contains_key(&id), "there is no text {id}");
            }
        }
        // One that comes later has to be added here, or it would be missed only by whoever reads the bare id.
        let mut code = vec![];
        read(
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")),
            &mut code,
        );
        for word in code
            .iter()
            .flat_map(|code| code.split('"').skip(1).step_by(2))
        {
            let id = word.split_once('{').map(|(begins, _)| begins);
            let id =
                id.filter(|begins| begins.starts_with("chat.") && !begins.contains([' ', '/']));
            if let Some(begins) = id {
                let known = PUT_TOGETHER.iter().any(|(known, _)| *known == begins);
                assert!(known, "what can follow {begins} is not written down");
            }
        }
    }
}
