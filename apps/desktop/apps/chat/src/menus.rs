//! What can be done with a conversation or a section of the list, as menus.

use crate::{Chat, place::Place, side::Shown, wire::Room};
use gpui::{
    Anchor, Anchored, AnyElement, App, Bounds, Canvas, Context, DismissEvent, Entity, Focusable,
    IntoElement, ParentElement, Pixels, Point, SharedString, Styled, Subscription, Window,
    anchored, canvas, deferred, point, px,
};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use ows_api::chat;
use ows_ui::{
    Calls, Sides, When, Words,
    frame::inner,
    open,
    parts::{confirm, menu_item, toast_problem},
    sides,
};
use std::{cell::Cell, rc::Rc};

const GAP: Pixels = px(4.);
const EDGE: Pixels = px(8.);

/// A button leaves the menu room to flip to its other side. A context menu stays at the pointer.
#[derive(Clone, Copy)]
pub enum MenuAt {
    Button(Bounds<Pixels>),
    Fixed(Point<Pixels>, Anchor),
}

impl From<Point<Pixels>> for MenuAt {
    fn from(at: Point<Pixels>) -> Self {
        Self::Fixed(at, Anchor::TopLeft)
    }
}

impl MenuAt {
    /// Leave the button visible even when neither side can show all the entries at once.
    pub fn room(self, window: &Window) -> Option<Pixels> {
        let Self::Button(button) = self else {
            return None;
        };
        let screen = inner(window);
        let above = button.top() - screen.top();
        let below = screen.bottom() - button.bottom();
        Some(above.max(below) - EDGE - GAP)
    }

    pub fn fit(self, menu: PopupMenu, window: &Window) -> PopupMenu {
        match self.room(window) {
            // The height limit applies to the list inside the popup's border.
            Some(height) => menu.scrollable(true).max_h(height - px(2.)),
            None => menu,
        }
    }

    pub fn place(self) -> Anchored {
        let place = match self {
            Self::Fixed(at, by) => anchored().anchor(by).position(at),
            Self::Button(bounds) => {
                let (by, corner) = if sides::from_the_right() {
                    (Anchor::TopRight, Anchor::BottomRight)
                } else {
                    (Anchor::TopLeft, Anchor::BottomLeft)
                };
                anchored()
                    .anchor(by)
                    .attach(bounds, corner)
                    .offset(point(px(0.), GAP))
            }
        };
        place.snap_to_window_with_margin(EDGE)
    }
}

/// The menu is drawn outside the row, which may no longer be under the pointer when the menu opens.
pub fn trigger() -> (Canvas<()>, impl Fn() -> MenuAt) {
    let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
    let kept = bounds.clone();
    let measure = canvas(move |bounds, _, _| kept.set(bounds), |_, _, _, _| {});
    (
        measure.absolute().top_0().at_start().size_full(),
        move || MenuAt::Button(bounds.get()),
    )
}

/// A menu that stands where it was asked for.
pub struct Popped {
    at: MenuAt,
    menu: Entity<PopupMenu>,
    _gone: Subscription,
}
impl Popped {
    pub fn draw(&self) -> AnyElement {
        let place = self.at.place();
        deferred(place.child(self.menu.clone()))
            .with_priority(2)
            .into_any_element()
    }
}

/// What a menu entry does.
pub type Does = Box<dyn Fn(&mut Chat, &mut Window, &mut Context<Chat>)>;
/// An entry: its name for the tour, its icon, its label, and what it does.
pub type Item = (SharedString, &'static str, SharedString, Does);
pub fn item(
    name: impl Into<SharedString>,
    icon: &'static str,
    label: SharedString,
    does: impl Fn(&mut Chat, &mut Window, &mut Context<Chat>) + 'static,
) -> Item {
    (name.into(), icon, label, Box::new(does))
}

impl Chat {
    pub fn pop(
        &mut self,
        at: MenuAt,
        groups: Vec<Vec<Item>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity();
        let menu = PopupMenu::build(window, cx, |menu, window, _| {
            let menu = at.fit(menu, window);
            let groups = groups.into_iter().filter(|group| !group.is_empty());
            groups.enumerate().fold(menu, |menu, (at, group)| {
                let menu = if at > 0 { menu.separator() } else { menu };
                group
                    .into_iter()
                    .fold(menu, |menu, (name, icon, label, does)| {
                        let view = view.clone();
                        let entry: PopupMenuItem = menu_item(name, icon, label);
                        menu.item(entry.on_click(move |_, window, cx| {
                            view.update(cx, |this, cx| does(this, window, cx));
                        }))
                    })
            })
        });
        menu.focus_handle(cx).focus(window, cx);
        let gone = cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            this.menu = None;
            cx.notify();
        });
        self.menu = Some(Popped {
            at,
            menu,
            _gone: gone,
        });
        cx.notify();
    }

    /// What begins something new.
    pub fn new_menu(&mut self, at: MenuAt, window: &mut Window, cx: &mut Context<Self>) {
        let vanishing = self.book.read(cx).status.ephemeral.as_ref();
        let vanishing = vanishing.is_some_and(|limits| limits.enabled);
        let mut chats = vec![item(
            "new conversation",
            "add_comment",
            cx.text("chat.startConversation"),
            Self::new_conversation,
        )];
        if vanishing {
            chats.push(item(
                "new ephemeral",
                "schedule",
                cx.text("chat.ephemeral.start"),
                Self::new_ephemeral,
            ));
        }
        chats.push(item(
            "find someone",
            "search",
            cx.text("chat.find.open"),
            Self::find_chat,
        ));
        chats.push(item(
            "own",
            "sticky_note_2",
            cx.text("chat.self.open"),
            Self::own_room,
        ));
        let spaces = vec![
            item(
                "new space",
                "group",
                cx.text("chat.createSpace"),
                Self::new_space,
            ),
            item(
                "browse",
                "explore",
                cx.text("chat.browseSpaces"),
                |_, window, cx| open(Place::Browse.route(), window, cx),
            ),
        ];
        self.pop(at, vec![chats, spaces], window, cx);
    }

    /// What a person can do with a conversation of the list.
    pub fn room_menu(&mut self, id: &str, at: MenuAt, window: &mut Window, cx: &mut Context<Self>) {
        let book = self.book.read(cx);
        let Some(room) = book.room(id).cloned() else {
            return;
        };
        let own = room.id.clone();
        let mut first = vec![];
        if room.is_unread() || room.mentions > 0 {
            first.push(item(
                "read",
                "mark_chat_read",
                cx.text("chat.markAllAsRead"),
                move |this, window, cx| {
                    this.book
                        .update(cx, |book, cx| book.mark_read(&own, window, cx));
                },
            ));
        } else if room.last.is_some() {
            first.push(item(
                "unread",
                "mark_chat_unread",
                cx.text("chat.markAsUnread"),
                move |this, window, cx| {
                    // An open conversation would be read again at once.
                    this.leave_place(&own, window, cx);
                    this.book
                        .update(cx, |book, cx| book.mark_unread(&own, window, cx));
                },
            ));
        }
        first.extend(Self::pin_item(&room, cx));
        let own = room.id.clone();
        first.push(item(
            "pop-out",
            "picture_in_picture_alt",
            cx.text("chat.popup.open"),
            move |this, window, cx| this.take_out(&own, window, cx),
        ));
        let news = self.news_items(&room, at, cx);
        let (id, label) = (room.id.clone(), cx.text("chat.sections.moveTo"));
        let place = vec![item(
            "move",
            "drive_file_move",
            label,
            move |this, window, cx| this.move_menu(&id, at, window, cx),
        )];
        let direct = if room.kind() == "direct" {
            self.direct_items(&room, cx)
        } else {
            vec![]
        };
        self.pop(at, vec![first, news, place, direct], window, cx);
    }

    /// Pins a conversation to the top of its list, or lets it go again.
    pub fn pin_item(room: &Room, cx: &App) -> Option<Item> {
        let pinned = room.pinned_at.is_some();
        let (icon, label) = if pinned {
            ("keep-fill", "chat.unpinConversation")
        } else {
            ("keep", "chat.pin")
        };
        let change = chat::PreferenceUpdateInput {
            conversation: Some(room.id.clone()),
            pinned: Some(!pinned),
            ..Default::default()
        };
        (room.kind() != "self").then(|| {
            item("pin", icon, cx.text(label), move |this, window, cx| {
                let change = change.clone();
                this.book
                    .update(cx, |book, cx| book.prefer(change, window, cx));
            })
        })
    }

    /// What there is to say about the notifications of a conversation.
    pub fn news_items(&self, room: &Room, at: MenuAt, cx: &Context<Self>) -> Vec<Item> {
        let to = |change: chat::PreferenceUpdateInput| {
            let id = room.id.clone();
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                let mut change = change.clone();
                change.conversation = Some(id.clone());
                this.book
                    .update(cx, |book, cx| book.prefer(change, window, cx));
            }
        };
        let mut news = vec![];
        if room.muted() {
            let change = chat::PreferenceUpdateInput {
                muted: Some(false),
                conversation_paused_until: Some(None),
                ..Default::default()
            };
            let label = cx.text("chat.sections.unmute");
            news.push(item("heed", "notifications_off", label, to(change)));
        } else {
            if room.paused_until(cx).is_some() {
                let change = chat::PreferenceUpdateInput {
                    conversation_paused_until: Some(None),
                    ..Default::default()
                };
                let label = cx.text("chat.resumeNotifications");
                news.push(item("resume", "notifications", label, to(change)));
            } else {
                let (id, label) = (room.id.clone(), cx.text("chat.pauseNotifications"));
                news.push(item(
                    "pause",
                    "notifications_off",
                    label,
                    move |this, window, cx| {
                        this.pause_menu(&id, at, window, cx);
                    },
                ));
            }
            let (id, label) = (room.id.clone(), cx.text("chat.notificationsShortcut"));
            news.push(item(
                "notify",
                "notifications",
                label,
                move |this, window, cx| this.notify_menu(&id, at, window, cx),
            ));
            let change = chat::PreferenceUpdateInput {
                muted: Some(true),
                conversation_paused_until: Some(None),
                ..Default::default()
            };
            let label = cx.text("chat.sections.mute");
            news.push(item("ignore", "notifications_off", label, to(change)));
        }
        news
    }

    /// What there is only for a conversation with one other person.
    pub fn direct_items(&self, room: &Room, cx: &Context<Self>) -> Vec<Item> {
        let blocked = room.blocked_by_me == Some(true);
        let (id, name) = (room.id.clone(), room.name(cx));
        let given = [("name", (&name.to_string()).into())];
        let title = cx.text_with("chat.dm.blockTitle", &given);
        let hint = cx.text_with("chat.dm.blockHint", &given);
        let lead = cx.text_with("chat.dm.deleteHint", &given);
        let block = |on: bool, id: &str| chat::PreferenceUpdateInput {
            conversation: Some(id.to_owned()),
            blocked: Some(on),
            ..Default::default()
        };
        let mut items = vec![];
        if blocked {
            let change = block(false, &id);
            let label = cx.text("chat.dm.unblock");
            items.push(item("unblock", "block", label, move |this, window, cx| {
                let change = change.clone();
                this.book
                    .update(cx, |book, cx| book.prefer(change, window, cx));
            }));
        } else if room.peer_departed != Some(true) {
            let change = block(true, &id);
            let label = cx.text("chat.dm.block");
            items.push(item("block", "block", label, move |this, window, cx| {
                let (book, change) = (this.book.clone(), change.clone());
                let agree = cx.text("chat.dm.block");
                let then = move |window: &mut Window, cx: &mut App| {
                    book.update(cx, |book, cx| book.prefer(change.clone(), window, cx));
                };
                confirm(title.clone(), hint.clone(), agree, true, then, window, cx);
            }));
        }
        let hidden = chat::PreferenceUpdateInput {
            conversation: Some(id.clone()),
            hidden: Some(true),
            ..Default::default()
        };
        let own = id.clone();
        let label = cx.text("chat.dm.hide");
        items.push(item(
            "hide",
            "visibility_off",
            label,
            move |this, window, cx| {
                this.leave_place(&own, window, cx);
                let change = hidden.clone();
                this.book
                    .update(cx, |book, cx| book.prefer(change, window, cx));
            },
        ));
        let label = cx.text("chat.dm.delete");
        items.push(item("delete", "delete", label, move |_, window, cx| {
            let (view, id) = (cx.entity(), id.clone());
            let (title, agree) = (
                cx.text("chat.dm.deleteTitle"),
                cx.text("chat.dm.confirmDelete"),
            );
            let then = move |window: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| this.forget(&id, window, cx));
            };
            confirm(title, lead.clone(), agree, true, then, window, cx);
        }));
        items
    }

    /// Goes Home where this conversation is the one that is open.
    pub fn leave_place(&mut self, room: &str, window: &mut Window, cx: &mut App) {
        if matches!(&self.place, Place::Room(place) if place.room == room) {
            self.leave(window, cx);
        }
    }
    /// Takes a direct conversation out of one's own history.
    fn forget(&mut self, room: &str, window: &mut Window, cx: &mut Context<Self>) {
        let input = chat::ConversationClearInput {
            conversation: room.to_owned(),
            hide: Some(true),
        };
        let room = room.to_owned();
        cx.call_in::<chat::ConversationClear>(window, input, move |this, answer, window, cx| {
            match answer {
                Ok(_) => {
                    this.leave_place(&room, window, cx);
                    this.book.update(cx, |book, cx| book.again(&room, cx));
                }
                Err(error) => toast_problem(&error, window, cx),
            }
        });
    }

    fn pause_menu(&mut self, id: &str, at: MenuAt, window: &mut Window, cx: &mut Context<Self>) {
        let offered = self.book.read(cx).status.notification_pause_minutes.clone();
        let offered = offered.unwrap_or_else(|| vec![30, 60, 120, 480, 1440]);
        let items = offered.into_iter().map(|minutes| {
            let label = if minutes % 60 == 0 {
                cx.text_with(
                    "chat.pauseDurationHours",
                    &[("count", (minutes / 60).into())],
                )
            } else {
                cx.text_with("chat.pauseMinutes", &[("count", minutes.into())])
            };
            let id = id.to_owned();
            item(
                format!("pause {minutes}"),
                "",
                label,
                move |this, window, cx| {
                    let until = cx.clock().now().timestamp().as_millisecond() + minutes * 60_000;
                    let change = chat::PreferenceUpdateInput {
                        conversation: Some(id.clone()),
                        conversation_paused_until: Some(Some(until)),
                        ..Default::default()
                    };
                    this.book
                        .update(cx, |book, cx| book.prefer(change, window, cx));
                },
            )
        });
        let items = items.collect();
        self.pop(at, vec![items], window, cx);
    }

    fn notify_menu(&mut self, id: &str, at: MenuAt, window: &mut Window, cx: &mut Context<Self>) {
        let Some(room) = self.book.read(cx).room(id) else {
            return;
        };
        let items = room
            .notify_levels(cx)
            .into_iter()
            .map(|(level, label, now)| {
                let id = id.to_owned();
                let icon = if now { "check" } else { "" };
                item(
                    format!("notify {level}"),
                    icon,
                    label,
                    move |this, window, cx| {
                        let change = chat::PreferenceUpdateInput {
                            conversation: Some(id.clone()),
                            notify: Some(level.into()),
                            ..Default::default()
                        };
                        this.book
                            .update(cx, |book, cx| book.prefer(change, window, cx));
                    },
                )
            });
        let items = items.collect();
        self.pop(at, vec![items], window, cx);
    }

    fn move_menu(&mut self, id: &str, at: MenuAt, window: &mut Window, cx: &mut Context<Self>) {
        let book = self.book.read(cx);
        let now = book.place_of(id);
        let own = book
            .sections
            .iter()
            .map(|section| (section.id.clone(), section.name.clone().into()));
        let built = [
            ("direct".to_owned(), cx.text("chat.directMessages")),
            ("spaces".to_owned(), cx.text("chat.spaces")),
        ];
        let items = own
            .chain(built)
            .map(|(section, name): (String, SharedString)| {
                let icon = if section == now {
                    "check"
                } else {
                    "drive_file_move"
                };
                let id = id.to_owned();
                item(
                    format!("into {name}"),
                    icon,
                    name,
                    move |this, window, cx| {
                        let section = section.clone();
                        this.book
                            .update(cx, |book, cx| book.put(&id, &section, window, cx));
                    },
                )
            });
        let items = items.collect();
        let room = id.to_owned();
        let new = vec![item(
            "into new",
            "add",
            cx.text("chat.sections.moveToNew"),
            move |this, window, cx| this.name_section(None, Some(room.clone()), window, cx),
        )];
        self.pop(at, vec![items, new], window, cx);
    }

    /// How a section is shown, and what can be done with one that the person made.
    pub fn section_menu(
        &mut self,
        id: &str,
        at: MenuAt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = Shown::of(id, cx);
        let label = if shown.alpha {
            "chat.sections.recent"
        } else {
            "chat.sections.alpha"
        };
        let order = id.to_owned();
        let display = vec![item(
            "sort",
            "sort_by_alpha",
            cx.text(label),
            move |this, _, cx| {
                Shown::change(&order, cx, |shown| shown.alpha = !shown.alpha);
                this.home.update(cx, |home, cx| home.arrange(cx));
            },
        )];
        let book = self.book.read(cx);
        let (order, section) = (book.order(), book.sections.iter().find(|own| own.id == id));
        let (section, mut own) = (section.cloned(), vec![]);
        if let Some(section) = section.clone() {
            let named = section.clone();
            own.push(item(
                "rename section",
                "edit",
                cx.text("chat.sections.rename"),
                move |this, window, cx| {
                    this.name_section(Some(named.clone()), None, window, cx);
                },
            ));
        }
        let shift = |by: isize| {
            let id = id.to_owned();
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.book
                    .update(cx, |book, cx| book.shift(&id, by, window, cx));
            }
        };
        if order.first().is_some_and(|first| first != id) {
            let label = cx.text("chat.sections.moveUp");
            own.push(item("section up", "arrow_upward", label, shift(-1)));
        }
        if order.last().is_some_and(|last| last != id) {
            let label = cx.text("chat.sections.moveDown");
            own.push(item("section down", "arrow_downward", label, shift(1)));
        }
        if let Some(section) = section {
            let label = cx.text("chat.sections.delete");
            own.push(item(
                "delete section",
                "delete",
                label,
                move |this, window, cx| {
                    let input = chat::SectionDeleteInput {
                        section: section.id.clone(),
                    };
                    this.book.update(cx, |_, cx| {
                        cx.call_in::<chat::SectionDelete>(
                            window,
                            input,
                            crate::book::Book::arranged,
                        );
                    });
                },
            ));
        }
        self.pop(at, vec![display, own], window, cx);
    }
}
