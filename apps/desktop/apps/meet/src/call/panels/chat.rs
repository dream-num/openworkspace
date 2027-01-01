//! What people in the call write to each other and the files they send with it. It stays with the call.

use super::{super::Room, attached::Attached, files, files::Files, mark};
use crate::page::{names::said, parts::link};
use gpui::{
    AnyElement, App, AppContext, ClipboardEntry, ClipboardItem, Context, Entity, ExternalPaths,
    ListAlignment, ListState, Render, Subscription, Window, div, list, prelude::*, px,
};
use gpui_component::{
    Disableable, WindowExt,
    input::{InputEvent, TextareaState},
};
use ows_api::{
    meet::{MessageList, MessageListInput, MessagePost, MessagePostInput, message_list::Message},
    rtc::call_get::Participant,
};
use ows_ui::{
    Calls as _, Loaded, Named, Paints, Route, Sides, When, Words, Workspace, open,
    parts::{
        Worded, column, failed, icon_button, quiet, row, small_button, toast_problem, waiting_rows,
    },
    people::{self, person},
    picture,
};

enum Session {
    Live(Entity<Room>, Entity<TextareaState>),
    History(String),
}

pub struct Chat {
    session: Session,
    messages: Loaded<Vec<Message>>,
    list: ListState,
    /// The files of the message that is being written, and those of the messages that are there.
    pub(super) attached: Vec<Attached>,
    files: Entity<Files>,
    /// Whether the person sees them now. What came while they did not is counted.
    open: bool,
    read: usize,
    sends: bool,
    _subscriptions: Vec<Subscription>,
}

impl Chat {
    pub fn new(room: Entity<Room>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = cx.text("meet.chat.placeholder");
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 5)
                .submit_on_enter(true)
                .placeholder(placeholder)
        });
        let entered = cx.subscribe_in(&input, window, |chat, _, event, window, cx| {
            if let InputEvent::PressEnter { shift: false, .. } = event {
                chat.send(window, cx);
            }
        });
        let followed = cx.follow(&["meet.message."], Self::fetch);
        Self::load(Session::Live(room, input), vec![entered, followed], cx)
    }

    fn load(
        session: Session,
        mut subscriptions: Vec<Subscription>,
        cx: &mut Context<Self>,
    ) -> Self {
        let files = cx.new(|_| Files::default());
        let known = cx.observe(&files, |chat, _, cx| {
            // A picture or a card is higher than the line that stood for it.
            chat.list.remeasure();
            cx.notify();
        });
        subscriptions.push(known);
        let mut chat = Self {
            session,
            messages: Loaded::Waiting,
            list: ListState::new(0, ListAlignment::Bottom, px(400.)),
            attached: vec![],
            files,
            open: false,
            read: 0,
            sends: false,
            _subscriptions: subscriptions,
        };
        chat.fetch(cx);
        chat
    }

    pub fn unread(&self) -> usize {
        let known = self.messages.ready().map_or(0, Vec::len);
        known.saturating_sub(self.read)
    }

    pub fn open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Session::Live(room, input) = &self.session else {
            return;
        };
        self.open = open;
        let this = cx.weak_entity();
        room.update(cx, |room, _| room.reads(this, open));
        if open {
            self.read = self.messages.ready().map_or(0, Vec::len);
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        cx.notify();
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Check access again at download time. Keep attachments under their own permissions.
        let call = self.call(cx);
        cx.call_in::<MessageList>(
            window,
            MessageListInput { call },
            |_, answer, window, cx| {
                let messages = match answer {
                    Ok(answer) => answer.messages,
                    Err(error) => return toast_problem(&error, window, cx),
                };
                let entries = messages
                    .iter()
                    .map(|message| {
                        let name = said(message.author.name.as_deref().unwrap_or_default(), cx);
                        let agent = if message.by_agent == Some(true) {
                            format!(" ({})", cx.text("meet.hosting.mark"))
                        } else {
                            String::new()
                        };
                        let mut lines = vec![format!("[{}] {name}{agent}", cx.long(message.at))];
                        if !message.text.is_empty() {
                            lines.push(message.text.clone());
                        }
                        if let Some(files) =
                            message.files.as_ref().filter(|files| !files.is_empty())
                        {
                            lines.push(format!(
                                "[{} · {}]",
                                cx.text("meet.callFiles"),
                                files.len()
                            ));
                        }
                        lines.join("\n")
                    })
                    .collect::<Vec<_>>();
                crate::after::save_text("meeting-chat.txt", entries.join("\n\n"), window, cx);
            },
        );
    }

    pub(super) fn call(&self, cx: &App) -> String {
        match &self.session {
            Session::Live(room, _) => room.read(cx).id().unwrap_or_default().to_owned(),
            Session::History(call) => call.clone(),
        }
    }

    fn fetch(&mut self, cx: &mut Context<Self>) {
        let call = self.call(cx);
        cx.call::<MessageList>(MessageListInput { call }, |chat, answer, cx| {
            // What was written before the person came is not new to count.
            let first = chat.messages.ready().is_none();
            chat.messages.take(answer.map(|answer| answer.messages));
            let known = chat.messages.ready().map_or(0, Vec::len);
            if first || chat.open {
                chat.read = known;
            }
            let shown = chat.list.item_count();
            if known > shown {
                chat.list.splice(shown..shown, known - shown);
            } else if known < shown {
                chat.list.reset(known);
            }
            let all = chat.messages.ready().into_iter().flatten();
            let files: Vec<_> = all
                .flat_map(|it| it.files.clone().unwrap_or_default())
                .collect();
            chat.files.update(cx, |known, cx| known.want(files, cx));
        });
    }

    fn paste(&mut self, item: &ClipboardItem, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let files = item.entries.iter().find_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().to_vec()),
            _ => None,
        });
        if let Some(files) = files {
            self.attach(files, window, cx);
            return true;
        }
        // Words that were copied with a picture of them are pasted as words.
        if item.text().is_some_and(|text| !text.trim().is_empty()) {
            return false;
        }
        self.attach_pictures(&picture::pasted(item), window, cx) > 0
    }

    /// Whether everything that belongs to the message is there.
    fn is_ready(&self) -> bool {
        self.attached.iter().all(|file| file.there().is_some())
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Session::Live(_, field) = &self.session else {
            return;
        };
        let text = field.read(cx).value().trim().to_owned();
        let files = self.attached.iter().filter_map(|file| file.there());
        let files: Vec<_> = files.map(str::to_owned).collect();
        if self.sends || !self.is_ready() || text.is_empty() && files.is_empty() {
            return;
        }
        self.sends = true;
        let input = MessagePostInput {
            call: self.call(cx),
            text: Some(text).filter(|text| !text.is_empty()),
            files: Some(files).filter(|files| !files.is_empty()),
        };
        cx.call_in::<MessagePost>(window, input, |chat, answer, window, cx| {
            chat.sends = false;
            match answer {
                Ok(_) => {
                    // What was written stays in the field until it is sent.
                    if let Session::Live(_, field) = &chat.session {
                        field.update(cx, |input, cx| input.set_value("", window, cx));
                    }
                    chat.attached.clear();
                    chat.fetch(cx);
                }
                Err(error) => toast_problem(&error, window, cx),
            }
        });
        cx.notify();
    }

    /// One message, with what is known of its files and of the one who wrote it.
    fn at(&self, at: usize, cx: &App) -> Option<(Message, Option<Participant>, Vec<Shown>)> {
        let message = self.messages.ready()?.get(at)?.clone();
        let known = |it: &&Participant| Some(&it.user.id) == message.author.id.as_ref();
        let author = match &self.session {
            Session::Live(room, _) => room.read(cx).people().find(known).cloned(),
            Session::History(_) => None,
        };
        let files = self.files.read(cx);
        let files = message
            .files
            .iter()
            .flatten()
            .map(|id| files.get(id).cloned());
        let files = files.collect();
        Some((message, author, files))
    }
}

/// A file of a message, or nothing while it is being asked for.
type Shown = Option<Option<ows_api::drive::file_list::File>>;

fn draw(chat: &Entity<Chat>, at: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let Some((message, author, files)) = chat.read(cx).at(at, cx) else {
        return div().into_any_element();
    };
    let id = message.author.id.clone().unwrap_or_default();
    let name = message.author.name.clone().unwrap_or_default();
    let mine = Workspace::of(cx).me.user.id == id;
    let shown = if mine {
        cx.text("meet.call.you")
    } else {
        said(&name, cx)
    };
    let known = chat.read(cx).files.clone();
    let files = files.into_iter().map(|file| match file {
        Some(file) => files::draw(&known, file.as_ref(), window, cx),
        None => div().h(px(44.)).into_any_element(),
    });
    let files: Vec<_> = files.collect();
    // What an agent wrote says so, whoever's agent it is.
    let agent = (message.by_agent == Some(true)).then(|| mark(cx));
    let head = row()
        .gap(px(8.))
        .child(
            div()
                .truncate()
                .font_weight(ows_ui::MEDIUM)
                .child(ows_ui::cut::cut(shown)),
        )
        .children(agent)
        .child(quiet(cx.short(message.at), cx));
    let picture = author.as_ref().and_then(|it| it.user.picture.clone());
    let face = match author.and_then(|it| it.agent) {
        Some(agent) => {
            let own = agent.face.map(|face| people::Face {
                shape: face.shape,
                color: face.color,
                eyes: face.eyes,
            });
            people::agent(&agent.of, said(&name, cx), own, "idle", 32.).still()
        }
        None => person(&id, name, picture, 32., cx),
    };
    // As wide as the panel, or a long line would run out of it.
    row()
        .w_full()
        .items_start()
        .px(px(16.))
        .py(px(8.))
        .gap(px(12.))
        .child(face)
        .child(
            column()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .child(head)
                .children((!message.text.is_empty()).then(|| div().says(message.text)))
                .children(files),
        )
        .into_any_element()
}

impl Render for Chat {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        let content = match &self.messages {
            Loaded::Waiting => waiting_rows(4).into_any_element(),
            Loaded::Failed(error) => {
                let chat = cx.entity();
                let again = move |_: &_, _: &mut Window, cx: &mut gpui::App| {
                    chat.update(cx, Self::fetch);
                };
                failed(error, again, cx).into_any_element()
            }
            Loaded::Ready(messages) if messages.is_empty() => {
                ows_ui::parts::empty("comment", cx.text("meet.chat.none"), None, cx)
                    .into_any_element()
            }
            Loaded::Ready(_) => {
                let chat = cx.entity();
                list(self.list.clone(), move |at, window, cx| {
                    draw(&chat, at, window, cx)
                })
                .size_full()
                .into_any_element()
            }
        };
        let Session::Live(_, input) = &self.session else {
            let shown = self.messages.ready().is_some_and(|items| !items.is_empty());
            return column()
                .size_full()
                .relative()
                .children(shown.then(|| {
                    row().flex_none().child(
                        small_button("export-chat")
                            .worded(cx.text("meet.chat.export"))
                            .on_click(cx.listener(|this, _, window, cx| this.export(window, cx)))
                            .named("export-chat"),
                    )
                }))
                .child(content)
                .when(shown, |body| body.named("saved-messages"))
                .into_any_element();
        };
        let chat = cx.entity();
        let field = ows_ui::parts::area(input, cx).on_paste(move |item, window, cx| {
            chat.update(cx, |chat, cx| chat.paste(item, window, cx))
        });
        let attaches = icon_button("attach", "attach_file", cx.text("meet.attach"))
            .on_click(cx.listener(|chat, _, window, cx| chat.ask_files(window, cx)))
            .named("attach");
        let sends = icon_button("send", "send", cx.text("meet.chat.send"))
            .loading(self.sends)
            .disabled(!self.is_ready())
            .on_click(cx.listener(|chat, _, window, cx| chat.send(window, cx)))
            .named("send");
        let ground = paint.primary_container;
        let writes = column()
            .flex_none()
            .relative()
            .p(px(16.))
            .gap(px(8.))
            .drag_over::<ExternalPaths>(move |frame, _, _, _| frame.bg(ground))
            .on_drop(cx.listener(|chat, dropped: &ExternalPaths, window, cx| {
                chat.attach(dropped.paths().to_vec(), window, cx);
            }))
            .children(self.draw_attached(cx))
            .child(
                row()
                    .items_end()
                    .gap(px(4.))
                    .child(div().relative().child(attaches))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .child(field)
                            .named("message"),
                    )
                    .child(div().relative().child(sends)),
            )
            .named("write");
        // What is meant for longer than the call is written in Chat.
        let leads = Workspace::of(cx).has("chat").then(|| {
            let then = |_: &_, window: &mut Window, cx: &mut App| {
                open(Route::of(["chat"]), window, cx);
            };
            let text = cx.text("meet.chat.openWorkspace");
            link("open-chat", text, then, cx).named("open-chat")
        });
        column()
            .size_full()
            .child(
                column()
                    .mx(px(20.))
                    .mb(px(8.))
                    .p(px(12.))
                    .gap(px(4.))
                    .items_to_start()
                    .rounded(px(8.))
                    .bg(paint.surface_container)
                    .child(quiet(cx.text("meet.chat.note"), cx))
                    .children(leads),
            )
            .child(div().flex_1().min_h_0().child(content))
            .child(writes)
            .into_any_element()
    }
}

/// Recheck participation each time. A recording link alone does not grant access to chat.
pub fn messages_button(call: &str, cx: &App) -> AnyElement {
    let call = call.to_owned();
    let title = cx.text("meet.chat.title");
    icon_button("history-chat", "comment", title.clone())
        .on_click(move |_, window, cx| {
            let chat = cx.new(|cx| Chat::load(Session::History(call.clone()), vec![], cx));
            let title = title.clone();
            window.open_dialog(cx, move |dialog, window, _| {
                let size = ows_ui::frame::inner(window).size;
                let width = f32::from(size.width - px(32.)).min(640.);
                ows_ui::parts::framed(dialog, title.clone(), width)
                    .child(div().h(size.height * 0.6).child(chat.clone()))
            });
        })
        .named("history-chat")
        .into_any_element()
}
