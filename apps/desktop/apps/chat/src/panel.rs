//! What opens beside a conversation: who is in it, its files, its board, its tasks and its threads.

use crate::{
    board::Board,
    book::Book,
    found::{Found, Of},
    marks,
    place::RoomPlace,
    tasks::Tasks,
    wire::Room,
};
use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Window, div, px,
};
use gpui_component::{
    Disableable, Sizable, input::InputState, menu::DropdownMenu, scroll::ScrollableElement,
};
use ows_api::chat;
use ows_ui::{
    Calls, Loaded, Named, Sides, When, Words, Workspace, open,
    parts::{
        Parts, Worded, column, empty, failed, glyph, icon_button, menu_words, quiet, row,
        small_button, switch, toast_problem, waiting,
    },
    people::person,
    who::{Card, known},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    Members,
    Files,
    Tasks,
    Threads,
    Board,
}
impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Members => "tool-members",
            Self::Files => "tool-files",
            Self::Tasks => "tool-tasks",
            Self::Threads => "tool-threads",
            Self::Board => "tool-board",
        }
    }
    /// Its symbol, which the page fills for some of them while they are open.
    pub fn icon(self, open: bool) -> &'static str {
        match self {
            Self::Members => "group",
            Self::Files if open => "folder_open-fill",
            Self::Files => "folder_open",
            Self::Tasks => "check_circle",
            Self::Threads if open => "forum-fill",
            Self::Threads => "forum",
            Self::Board if open => "keep-fill",
            Self::Board => "keep",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Members => "chat.people",
            Self::Files => "chat.sharedFiles",
            Self::Tasks => "chat.tasks.title",
            Self::Threads => "chat.threads",
            Self::Board => "chat.board",
        }
    }
}

/// What a panel shows, as far as it has been read.
pub enum What {
    Members(Loaded<Vec<chat::member_list::Member>>),
    Files(Loaded<Vec<chat::file_list::File>>),
    Board(Loaded<Board>),
    Tasks(Entity<Tasks>),
    Threads(Entity<Found>),
}
pub struct Panel {
    book: Entity<Book>,
    pub room: Room,
    pub tool: Tool,
    pub what: What,
    /// A link that is about to be sent and put on the board.
    pub link: Entity<InputState>,
    /// A message that was sent for the board and could not be pinned.
    pub unpinned: Option<String>,
    publishers: Option<Loaded<chat::PushListOutput>>,
    changing_publisher: bool,
    _follows: Option<Subscription>,
}

impl Panel {
    pub fn new(
        book: Entity<Book>,
        room: Room,
        tool: Tool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let what = match tool {
            Tool::Members => What::Members(Loaded::Waiting),
            Tool::Files => What::Files(Loaded::Waiting),
            Tool::Board => What::Board(Loaded::Waiting),
            Tool::Tasks => What::Tasks(cx.new(|cx| Tasks::new(book.clone(), room.clone(), cx))),
            Tool::Threads => {
                let of = Of::Threads(room.id.clone());
                What::Threads(cx.new(|cx| Found::new(book.clone(), of, window, cx)))
            }
        };
        let hint = cx.text("chat.board.link");
        let link = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let kinds: &[&'static str] = match tool {
            Tool::Members => &["chat.member.", "chat.membership.", "chat.conversation."],
            Tool::Files | Tool::Board => &["chat.message."],
            Tool::Tasks | Tool::Threads => &[],
        };
        let mut this = Self {
            book,
            room,
            tool,
            what,
            link,
            unpinned: None,
            publishers: None,
            changing_publisher: false,
            _follows: None,
        };
        this.read(cx);
        if !kinds.is_empty() {
            this._follows = Some(cx.follow(kinds, Self::read));
        }
        this
    }

    pub fn read(&mut self, cx: &mut Context<Self>) {
        let conversation = self.room.id.clone();
        match &self.what {
            What::Members(_) => {
                let input = chat::MemberListInput { conversation };
                cx.call::<chat::MemberList>(input, |this, members, _| {
                    if let What::Members(shown) = &mut this.what {
                        shown.take(members);
                    }
                });
            }
            What::Files(_) => {
                let input = chat::FileListInput {
                    conversation,
                    before: None,
                    limit: Some(100),
                };
                cx.call::<chat::FileList>(input, |this, files, _| {
                    if let What::Files(shown) = &mut this.what {
                        shown.take(files);
                    }
                });
            }
            What::Board(_) => self.read_board(cx),
            What::Tasks(_) | What::Threads(_) => {}
        }
    }

    fn members(&self, members: &[chat::member_list::Member], cx: &mut Context<Self>) -> AnyElement {
        let me = Workspace::of(cx).me.user.id.clone();
        let roles = self.room.allows("manageRoles");
        let removes = self.room.allows("removeMembers");
        let lines = members.iter().map(|member| {
            let owner = member.is_owner == Some(true);
            let manager = member.role == "manager";
            let outside = member.external == Some(true);
            let role = if owner {
                Some("chat.owner")
            } else {
                manager.then_some("chat.manager")
            };
            let who: SharedString = if member.id == me {
                format!("{} {}", member.name, cx.text("chat.youMark")).into()
            } else {
                member.name.clone().into()
            };
            let mut acts: Vec<(&str, &str)> = vec![];
            if roles && member.id != me && !outside {
                acts.push(if manager {
                    ("member", "chat.removeManager")
                } else {
                    ("manager", "chat.makeManager")
                });
                acts.push(("owner", "chat.transferOwner"));
            }
            if removes && member.id != me && !owner && (!manager || roles) {
                acts.push(("remove", "chat.removeFromSpace"));
            }
            let menu = (!acts.is_empty()).then(|| {
                let (view, name) = (cx.entity(), member.name.clone());
                let (member, label) = (member.clone(), cx.text("chat.moreOptions"));
                let acts: Vec<_> = acts
                    .into_iter()
                    .map(|(act, label)| (act.to_owned(), cx.text(label)))
                    .collect();
                let button = icon_button(
                    SharedString::from(format!("menu {}", member.id)),
                    "more_vert",
                    label,
                );
                let button = button.small().dropdown_menu(move |menu, _, _| {
                    acts.iter().fold(menu, |menu, (act, label)| {
                        let (view, member, act) = (view.clone(), member.clone(), act.clone());
                        let entry = menu_words(format!("member {act}"), label.clone());
                        menu.item(entry.on_click(move |_, window, cx| {
                            view.update(cx, |this, cx| this.change(&member, &act, window, cx));
                        }))
                    })
                });
                div()
                    .relative()
                    .child(button)
                    .named(format!("member-menu {name}"))
            });
            let sources = member.sources.as_ref().map(|sources| {
                let groups = sources
                    .groups
                    .iter()
                    .map(|name| cx.text_with("chat.sources.group", &[("name", name.into())]));
                let mut words: Vec<SharedString> = groups.collect();
                if sources.hidden {
                    words.push(cx.text("chat.sources.hidden"));
                }
                words.join(", ")
            });
            let sources = sources.filter(|words| !words.is_empty());
            let (name, picture) = (member.name.clone(), member.picture.clone());
            let email = member.email.clone();
            let mail = email.clone().map(|email| quiet(email, cx).truncate());
            let shown = row()
                .w_full()
                .gap(px(10.))
                .child(person(&member.id, name.clone(), picture.clone(), 32., cx))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(ows_ui::cut::cut(who.clone())))
                        .children(mail)
                        .children(sources.map(|words| quiet(words, cx).truncate())),
                );
            let card = Card {
                guest: outside,
                state: member.state.clone(),
                ..Card::person(&member.id, name.clone())
                    .picture(picture)
                    .email(email)
            };
            row()
                .w_full()
                .gap(px(10.))
                .px(px(16.))
                .py(px(6.))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .child(
                            known(
                                SharedString::from(format!("member {}", member.id)),
                                card,
                                shown,
                            )
                            .label(who),
                        )
                        .named(format!("member {name}")),
                )
                .children(outside.then(|| marks::outside(cx.text("chat.external"), cx)))
                .children(role.map(|role| quiet(cx.text(role), cx)))
                .children(menu)
                .into_any_element()
        });
        let lines: Parts = lines.collect();
        let room = self.room.clone();
        let add = (self.room.is_group() && self.room.allows("addMembers")).then(|| {
            let button = small_button("add-people")
                .icon(glyph("add"))
                .worded(cx.text("chat.addPeople"));
            button
                .on_click(move |_, window, cx| crate::manage::ask_people(&room, window, cx))
                .named("panel-add-people")
        });
        column()
            .children(add.map(|add| row().px(px(16.)).pt(px(12.)).pb(px(4.)).child(add)))
            .children(crate::agent::agent_member(&self.room, cx))
            .children(
                (self.room.is_group()
                    && self.room.encrypted != Some(true)
                    && members
                        .iter()
                        .any(|m| m.id == me && m.is_owner == Some(true)))
                .then(|| self.publishers(cx)),
            )
            .children(lines)
            .into_any_element()
    }
    fn read_publishers(&mut self, cx: &mut Context<Self>) {
        self.publishers = Some(Loaded::Waiting);
        cx.notify();
        let input = chat::PushListInput {
            conversation: Some(self.room.id.clone()),
            user: None,
        };
        cx.call::<chat::PushList>(input, |this, result, _| {
            if let Some(list) = &mut this.publishers {
                list.take(result);
            }
        });
    }

    fn publishers(&self, cx: &mut Context<Self>) -> AnyElement {
        let button = small_button("publishers")
            .worded(cx.text("chat.push.group"))
            .disabled(self.changing_publisher)
            .on_click(cx.listener(|this, _, _, cx| {
                if this.publishers.take().is_some() {
                    cx.notify();
                } else {
                    this.read_publishers(cx);
                }
            }));
        let panel = column().px(px(16.)).py(px(8.)).gap(px(8.)).child(button);
        let Some(list) = &self.publishers else {
            return panel.into_any_element();
        };
        let panel = panel.child(quiet(cx.text("chat.push.groupHelp"), cx));
        match list {
            Loaded::Waiting => panel.child(waiting(cx)),
            Loaded::Failed(error) => panel.child(failed(
                error,
                cx.listener(|this, _, _, cx| this.read_publishers(cx)),
                cx,
            )),
            Loaded::Ready(list) if list.accounts.is_empty() => {
                panel.child(quiet(cx.text("chat.push.empty"), cx))
            }
            Loaded::Ready(list) => panel.children(list.accounts.iter().map(|account| {
                let id = account.id.clone();
                let label = SharedString::from(format!("{} · {}", account.name, id));
                let toggle = switch(SharedString::from(format!("publisher {id}")), cx)
                    .accessibility_label(label.clone())
                    .checked(account.enabled)
                    .disabled(self.changing_publisher)
                    .on_click(cx.listener(move |this, enabled: &bool, window, cx| {
                        if this.changing_publisher {
                            return;
                        }
                        this.changing_publisher = true;
                        cx.notify();
                        let input = chat::PushSetInput {
                            account: id.clone(),
                            conversation: Some(this.room.id.clone()),
                            user: None,
                            enabled: *enabled,
                        };
                        cx.call_in::<chat::PushSet>(window, input, |this, answer, window, cx| {
                            this.changing_publisher = false;
                            if let Err(error) = answer {
                                toast_problem(&error, window, cx);
                            }
                            this.read_publishers(cx);
                        });
                    }));
                row()
                    .gap(px(12.))
                    .child(div().flex_1().min_w_0().says(label))
                    .child(toggle)
            })),
        }
        .into_any_element()
    }

    fn change(
        &mut self,
        member: &chat::member_list::Member,
        act: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (conversation, user) = (self.room.id.clone(), member.id.clone());
        if act == "remove" {
            let input = chat::MemberRemoveInput { conversation, user };
            cx.call_in::<chat::MemberRemove>(window, input, |this, answer, window, cx| {
                this.changed(answer.map(|_| ()), window, cx);
            });
            return;
        }
        let input = chat::MemberUpdateInput {
            conversation,
            user,
            role: act.to_owned(),
        };
        if act != "owner" {
            cx.call_in::<chat::MemberUpdate>(window, input, |this, answer, window, cx| {
                this.changed(answer.map(|_| ()), window, cx);
            });
            return;
        }
        let (view, title) = (cx.entity(), cx.text("chat.transferOwner"));
        let lead = cx.text_with("chat.confirmOwner", &[("name", (&member.name).into())]);
        let then = move |window: &mut Window, cx: &mut App| {
            let input = input.clone();
            view.update(cx, |_, cx| {
                cx.call_in::<chat::MemberUpdate>(window, input, |this, answer, window, cx| {
                    this.changed(answer.map(|_| ()), window, cx);
                });
            });
        };
        ows_ui::parts::confirm(title.clone(), lead, title, true, then, window, cx);
    }
    pub fn changed(
        &mut self,
        answer: ows_ui::Answer<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = answer {
            toast_problem(&error, window, cx);
        }
        let id = self.room.id.clone();
        self.book.update(cx, |book, cx| book.again(&id, cx));
        self.read(cx);
    }

    fn files(&self, files: &[chat::file_list::File], cx: &mut Context<Self>) -> AnyElement {
        let lines = files.iter().map(|one| {
            let place = RoomPlace::of(&self.room.id)
                .thread(one.thread.as_deref())
                .message(&one.message);
            let place = place.route();
            let who = one
                .sender
                .as_ref()
                .map(|sender| sender.name.clone())
                .unwrap_or_default();
            let at = one
                .sent_at
                .map(|at| cx.clock().short(at))
                .unwrap_or_default();
            let there = icon_button(
                SharedString::from(format!("there {}", one.message)),
                "comment",
                cx.text("chat.goToMessage"),
            )
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                open(place.clone(), window, cx);
            });
            crate::card::line(&one.file, format!("{who} \u{b7} {at}").into(), cx)
                .child(there.named(format!(
                    "there {}",
                    one.file.name.clone().unwrap_or_default()
                )))
                .into_any_element()
        });
        column()
            .py(px(8.))
            .children(lines.collect::<Vec<_>>())
            .into_any_element()
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        fn part<T>(
            this: &Panel,
            loaded: &Loaded<T>,
            draw: impl FnOnce(&Panel, &T, &mut Context<Panel>) -> AnyElement,
            cx: &mut Context<Panel>,
        ) -> AnyElement {
            match loaded {
                Loaded::Waiting => waiting(cx).into_any_element(),
                Loaded::Failed(error) => {
                    failed(error, cx.listener(|this, _, _, cx| this.read(cx)), cx)
                        .into_any_element()
                }
                Loaded::Ready(read) => {
                    let body = draw(this, read, cx);
                    div()
                        .size_full()
                        .pb(px(12.))
                        .child(body)
                        .overflow_y_scrollbar()
                        .into_any_element()
                }
            }
        }
        let body = match &self.what {
            What::Members(members) => part(
                self,
                members,
                |this, members, cx| this.members(members, cx),
                cx,
            ),
            What::Files(files) => part(
                self,
                files,
                |this, files, cx| {
                    if files.is_empty() {
                        return empty("folder_open", cx.text("chat.noFiles"), None, cx)
                            .into_any_element();
                    }
                    this.files(files, cx)
                },
                cx,
            ),
            What::Board(board) => part(self, board, |this, board, cx| this.board(board, cx), cx),
            What::Tasks(tasks) => tasks.clone().into_any_element(),
            What::Threads(threads) => threads.clone().into_any_element(),
        };
        div().size_full().child(body)
    }
}
