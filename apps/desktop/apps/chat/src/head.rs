//! The head of a conversation: what it is, and what can be opened and done from there.

use crate::{
    Chat,
    agent::{agent_entry, open_agent},
    apps::question_title,
    arrange::{arranges, ask_meeting},
    faces::room_face,
    marks,
    menus::{MenuAt, item, trigger},
    panel::Tool,
    place::{Place, RoomPlace, Terms},
    wire::Room,
};
use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Styled, Window, div, prelude::*, px,
};
use gpui_component::Selectable;
use ows_api::chat;
use ows_ui::{
    Named, Paints, Sides, Words, Workspace, apart, open,
    parts::{
        Pressed, Worded, column, heading, icon_button, main_head, quiet, row, signed, small_button,
        symbol, toast,
    },
};

impl Chat {
    pub fn head(&self, room: &Room, narrow: bool, cx: &mut Context<Self>) -> Div {
        main_head(cx)
            // The picture stands over those of the messages, and the name over theirs.
            .ps(px(20.))
            .gap(px(8.))
            .children(self.name_and_tools(room, narrow, cx))
    }
    /// The same in the bar of a window of its own.
    pub fn window_head(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let room = self.shown_room(cx).filter(|_| self.apart)?;
        let head = apart::bar(cx).child(
            row()
                .flex_1()
                .min_w_0()
                .pe(px(8.))
                .gap(px(8.))
                .children(self.name_and_tools(&room, true, cx)),
        );
        Some(head.into_any_element())
    }

    /// `narrow` puts the tools behind one button, so that the name of the conversation stays to be read.
    fn name_and_tools(&self, room: &Room, narrow: bool, cx: &mut Context<Self>) -> [Div; 3] {
        let members = room.member_count.unwrap_or(0);
        let lead = match room.kind() {
            "space" => Some(cx.text_with("chat.memberCount", &[("count", members.into())])),
            "group" => Some(cx.text_with("chat.groupOf", &[("count", members.into())])),
            "self" => Some(cx.text("chat.self.subtitle")),
            _ => None,
        };
        let mark = |words: &str| marks::note(cx.text(words), cx);
        let history = (!matches!(room.kind(), "self" | "ephemeral")).then(|| {
            let on = room.history_enabled != Some(false);
            mark(if on {
                "chat.history.isOn"
            } else {
                "chat.history.isOff"
            })
        });
        let ephemeral = room.ephemeral.as_ref().map(|ends| {
            let words = mark(if ends.ended_at.is_some() {
                "chat.ephemeral.endedBadge"
            } else {
                "chat.ephemeral.badge"
            });
            signed(words, "schedule")
        });
        let gone = (room.peer_departed == Some(true)).then(|| {
            let erased = room.peer_state.as_deref() == Some("erased");
            mark(if erased {
                "chat.deletedUser"
            } else {
                "chat.formerMember"
            })
        });
        let external =
            (room.external == Some(true)).then(|| marks::outside(cx.text("chat.external"), cx));
        let agent = agent_entry(room, cx);
        let id = room.id.clone();
        let (measure, at) = trigger();
        let title = row()
            .id("room-title")
            .relative()
            .occlude()
            .max_w_full()
            .min_w_0()
            .gap(px(2.))
            .px(px(6.))
            .rounded(px(6.))
            .aria_label(room.name(cx))
            .pressed(cx.paint().focus_ring)
            .hover(|title| title.bg(cx.paint().state_hover))
            .child(heading(room.name(cx)).line_height(px(20.)))
            .child(
                symbol("keyboard_arrow_down")
                    .flex_none()
                    .size(px(16.))
                    .text_color(cx.paint().on_surface_variant),
            )
            .child(measure)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.head_menu(&id, at(), window, cx);
            }))
            .named("room-title");
        let under = row()
            .ps(px(6.))
            .max_w_full()
            .overflow_hidden()
            .gap(px(6.))
            .children(lead.map(|lead| quiet(lead, cx)))
            .children(gone)
            .children(external)
            .children(ephemeral)
            .children(history)
            .children(agent.map(|agent| div().min_w_0().occlude().child(agent)));
        [
            div().flex_none().child(room_face(room, 32., cx)),
            column()
                .flex_1()
                .min_w_0()
                .items_to_start()
                .child(title)
                .child(under),
            row()
                .flex_none()
                .occlude()
                .gap(px(4.))
                .children(self.ephemeral_tools(room, cx))
                .children(self.call_buttons(room, cx))
                .children(self.tools(room, narrow, cx)),
        ]
    }

    fn ephemeral_tools(&self, room: &Room, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(ends) = room
            .ephemeral
            .as_ref()
            .filter(|ends| ends.ended_at.is_none())
        else {
            return vec![];
        };
        let mine = ends.initiator == Workspace::of(cx).me.user.id;
        let (timed, ended) = (room.clone(), room.clone());
        let button = |name: &'static str, label: &str| small_button(name).worded(cx.text(label));
        let timers = mine.then(|| {
            button("timers", "chat.ephemeral.timersAction")
                .on_click(
                    cx.listener(move |this, _, window, cx| this.ask_timers(&timed, window, cx)),
                )
                .named("timers")
                .into_any_element()
        });
        let end = button("end-chat", "chat.ephemeral.endAction")
            .on_click(cx.listener(move |this, _, window, cx| this.ask_end(&ended, window, cx)))
            .named("end-chat")
            .into_any_element();
        timers.into_iter().chain([end]).collect()
    }

    /// The buttons that open something beside the conversation.
    pub fn search_room(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(room) = self
            .shown_room(cx)
            .filter(|room| room.kind() != "ephemeral")
        {
            open(
                Place::Search(Terms {
                    room: Some(room.id.clone()),
                    ..Terms::default()
                })
                .route(),
                window,
                cx,
            );
        } else {
            cx.propagate();
        }
    }

    fn tools(&self, room: &Room, narrow: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if room.kind() == "ephemeral" {
            return vec![];
        }
        let own = room.kind() == "self";
        let search = Place::Search(Terms {
            room: Some(room.id.clone()),
            ..Terms::default()
        });
        let tasks = Workspace::of(cx).has("todos") && !own;
        let tools = [
            (Tool::Members, true),
            (Tool::Files, true),
            (Tool::Tasks, tasks),
            (Tool::Threads, true),
            (Tool::Board, !own),
        ];
        let tools = tools.into_iter().filter(|(_, there)| *there);
        let tools: Vec<_> = tools.map(|(tool, _)| tool).collect();
        let key = ows_ui::shortcuts::Key::FindChat;
        let label = key.tip(&cx.text(key.label()));
        let popup = (!self.apart).then(|| (room.id.clone(), cx.text("chat.popup.open")));
        if narrow {
            let (measure, at) = trigger();
            let all = icon_button("room-tools", "more_vert", cx.text("chat.menu.tools"))
                .selected(self.tool.is_some())
                .child(measure)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let search = search.clone();
                    let search = item("search-room", "search", label.clone(), move |_, w, cx| {
                        open(search.route(), w, cx);
                    });
                    let tools = tools.iter().map(|tool| {
                        let tool = *tool;
                        let label = cx.text(tool.label());
                        item(
                            tool.name(),
                            tool.icon(false),
                            label,
                            move |this, window, cx| {
                                this.use_tool(Some(tool), window, cx);
                            },
                        )
                    });
                    let tools = tools.collect();
                    let popup = popup.clone().map(|(id, label)| {
                        item(
                            "pop-out",
                            "picture_in_picture_alt",
                            label,
                            move |this, window, cx| {
                                this.take_out(&id, window, cx);
                            },
                        )
                    });
                    let more = [search].into_iter().chain(popup).collect();
                    this.pop(at(), vec![more, tools], window, cx);
                }));
            return vec![all.named("room-tools").into_any_element()];
        }
        let search = icon_button("search-room", "search", label)
            .on_click(move |_, window, cx| open(search.route(), window, cx))
            .named("search-room")
            .into_any_element();
        let quiet_ink = cx.paint().on_surface_variant;
        let tools = tools.into_iter().map(|tool| {
            let on = self.tool == Some(tool);
            icon_button(tool.name(), tool.icon(on), cx.text(tool.label()))
                // Whom one speaks with is asked for more often than what they keep.
                .when(tool != Tool::Members && !on, |button| {
                    button.text_color(quiet_ink)
                })
                .selected(on)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.use_tool((this.tool != Some(tool)).then_some(tool), window, cx);
                }))
                .named(tool.name())
                .into_any_element()
        });
        let popup = popup.map(|(id, label)| {
            icon_button("pop-out", "picture_in_picture_alt", label)
                .text_color(quiet_ink)
                .on_click(cx.listener(move |this, _, window, cx| this.take_out(&id, window, cx)))
                .named("pop-out")
                .into_any_element()
        });
        let mut tools = tools.collect::<Vec<_>>().into_iter();
        let members = tools.next();
        let line = div()
            .flex_none()
            .mx(px(4.))
            .w(px(1.))
            .h(px(18.))
            .bg(cx.paint().outline_variant);
        let first = [search].into_iter().chain(members);
        let rest = [line.into_any_element()].into_iter().chain(tools);
        first.chain(rest).chain(popup).collect()
    }

    /// What can be done with the conversation that is open.
    fn head_menu(&mut self, id: &str, at: MenuAt, window: &mut Window, cx: &mut Context<Self>) {
        let Some(room) = self.shown_room(cx) else {
            return;
        };
        let starred = room.starred == Some(true);
        let change = chat::PreferenceUpdateInput {
            conversation: Some(room.id.clone()),
            starred: Some(!starred),
            ..Default::default()
        };
        let label = cx.text(if starred { "chat.unstar" } else { "chat.star" });
        let link = Workspace::of(cx)
            .api
            .address()
            .at(&format!("/{}", RoomPlace::of(id).route()));
        let star = if starred { "star-fill" } else { "star" };
        let mut keep = vec![
            item("star", star, label, move |this, window, cx| {
                let change = change.clone();
                this.book
                    .update(cx, |book, cx| book.prefer(change, window, cx));
            }),
            item(
                "copy-link",
                "link",
                cx.text("chat.copyRoomLink"),
                move |_, window, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(link.clone()));
                    toast(cx.text("chat.linkCopied"), window, cx);
                },
            ),
        ];
        keep.splice(1..1, Self::pin_item(&room, cx));
        let mut manage = vec![];
        let to = |does: fn(&mut Self, &Room, &mut Window, &mut Context<Self>)| {
            let room = room.clone();
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                does(this, &room, window, cx)
            }
        };
        if room.is_group() && room.allows("addMembers") {
            let label = cx.text("chat.addPeople");
            manage.push(item("add-people", "add", label, to(Self::add_people)));
        }
        if room.is_space() {
            let label = cx.text("chat.spaceSettings");
            manage.push(item(
                "room-settings",
                "settings",
                label,
                to(Self::space_settings),
            ));
            let label = cx.text("chat.rules.title");
            let show = to(Self::show_forwarding);
            manage.push(item("forwarding", marks::FORWARD, label, show));
            // Where there is none, a manager who may not appoint one is told why.
            if room.agent.is_some() || room.manages() {
                let label = cx.text(if room.agent.is_some() {
                    "chat.spaceAgent.about"
                } else {
                    "chat.spaceAgent.title"
                });
                let agent = to(|_, room, window, cx| open_agent(room, window, cx));
                manage.push(item("room-agent", "app-agent", label, agent));
            }
        } else if room.allows("toggleHistory")
            && room.kind() != "ephemeral"
            && room.kind() != "self"
        {
            let on = room.history_enabled != Some(false);
            let label = cx.text(if on {
                "chat.history.turnOff"
            } else {
                "chat.history.turnOn"
            });
            manage.push(item("history", "schedule", label, to(Self::turn_history)));
        }
        if room.is_group() && room.allows("changeAvatar") {
            let label = cx.text("chat.cover.change");
            manage.push(item("cover", "group", label, to(Self::choose_cover)));
            if room
                .avatar_url
                .as_ref()
                .is_some_and(|cover| !cover.is_empty())
            {
                let label = cx.text("chat.cover.restore");
                manage.push(item("no-cover", "undo", label, to(Self::clear_cover)));
            }
        }
        if room.kind() == "group" && room.allows("manageRoles") {
            if room.encrypted != Some(true) {
                let label = cx.text("chat.secretary.groupSettings");
                let settings = to(Self::group_settings);
                manage.push(item("group-settings", "settings", label, settings));
            }
            let label = cx.text("chat.makeSpace");
            manage.push(item(
                "make-space",
                "workspaces",
                label,
                to(Self::make_space),
            ));
        }
        if room.allows("enableApps") && room.kind() != "self" && room.kind() != "ephemeral" {
            let label = cx.text("chat.appsAndIntegrations");
            manage.push(item("apps", "grid_view", label, to(Self::show_apps)));
        }
        let asked = room.mentionable_organization_agents.iter().flatten();
        let mut tools: Vec<_> = asked
            .map(|agent| {
                let place = RoomPlace {
                    ask: Some(agent.id.clone()),
                    ..RoomPlace::of(id)
                };
                let label = question_title(&room, &agent.name, cx);
                let name = format!("ask {}", agent.name);
                item(name, "app-agent", label, move |_, window, cx| {
                    open(place.route(), window, cx)
                })
            })
            .collect();
        if arranges(&room) {
            let label = cx.text("chat.meeting.arrange");
            tools.push(item(
                "arrange",
                "calendar_month",
                label,
                to(|_, room, window, cx| ask_meeting(room, None, window, cx)),
            ));
        }
        let mut exit = vec![];
        if room.kind() != "ephemeral" {
            let label = cx.text("chat.clearHistory.action");
            exit.push(item("clear", "history", label, to(Self::ask_clear)));
        }
        if room.allows("leave") && room.is_group() {
            let label = cx.text(if room.is_space() {
                "chat.leave"
            } else {
                "chat.leaveGroup"
            });
            exit.push(item("leave", "logout", label, to(Self::ask_leave)));
        }
        if room.is_space() && room.allows("deleteSpace") {
            let label = cx.text("chat.deleteSpace");
            exit.push(item("delete-space", "delete", label, to(Self::ask_delete)));
        }
        if room.kind() == "direct" {
            exit.extend(self.direct_items(&room, cx));
        }
        let news = self.news_items(&room, at, cx);
        self.pop(at, vec![keep, news, tools, manage, exit], window, cx);
    }
}
