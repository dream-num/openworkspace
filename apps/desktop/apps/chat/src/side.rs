//! The groups on the left: Home, mentions and stars, then direct messages, spaces and the sections a person made
//! themselves in an order of their own, and apps. Each is one line, and the list beside them shows what is in the one
//! that is chosen.

use crate::{Chat, marks, menus::trigger, place::Group};
use gpui::{
    AnyElement, App, Context, Div, IntoElement, MouseButton, MouseDownEvent, ParentElement, Render,
    SharedString, Stateful, Styled, Window, div, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use ows_ui::{
    Named, Paints, Sides, Words, Workspace,
    parts::{count, row, side, side_button, side_head, side_row, side_row_button, symbol},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How high a group is.
const LINE: f32 = 32.;

/// How the list of a group is shown on this computer.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shown {
    pub alpha: bool,
}
impl Shown {
    fn name(section: &str) -> String {
        format!("chat.section/{section}")
    }
    pub fn of(section: &str, cx: &App) -> Self {
        let store = &Workspace::of(cx).store;
        store.choice(&Self::name(section)).unwrap_or_default()
    }
    pub fn change(section: &str, cx: &App, change: impl FnOnce(&mut Self)) {
        let mut shown = Self::of(section, cx);
        change(&mut shown);
        Workspace::of(cx).store.choose(&Self::name(section), &shown);
    }
}

/// A conversation that is dragged to a section, or a section that is dragged to another place.
#[derive(Clone)]
pub struct Dragged {
    pub id: String,
    pub name: SharedString,
}
impl Render for Dragged {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paint = cx.paint();
        div()
            .px(px(10.))
            .py(px(4.))
            .rounded(px(6.))
            .bg(paint.side_selected)
            .text_color(paint.on_side_selected)
            .says(self.name.clone())
    }
}
/// A section that is dragged to another place in the list.
struct DraggedSection(Dragged);

impl Chat {
    /// Shows another list. What is open beside it stays.
    pub fn turn_to(&mut self, group: Group, window: &mut Window, cx: &mut Context<Self>) {
        // One goes back from a passing list to the one before, and not to another passing one.
        if !matches!(self.group, Group::Browse | Group::Search) {
            self.from = self.group.clone();
        }
        self.over = false;
        self.group = group;
        let of = match &self.group {
            Group::Home => Some(None),
            Group::Section(id) => Some(Some(id.clone())),
            _ => None,
        };
        if let Some(of) = of {
            self.home.update(cx, |home, cx| home.turn(of, cx));
        }
        if let Some(place) = self.group.place() {
            self.find(&place, window, cx);
        }
        cx.notify();
    }

    /// The groups, each with what is new in it.
    pub fn side(&self, cx: &mut Context<Self>) -> Div {
        let book = self.book.read(cx);
        let absent = book.absent;
        let mentions = book.mentions() + self.counts.read(cx).mentions(cx);
        let asked = book.invitations.len();
        let told = self.counts.read(cx).all(cx);
        let sections = if absent { vec![] } else { book.order() };
        let new = self.new_in(cx);
        let new = |id: &str, cx: &App| {
            let (unread, named) = new.get(id).copied().unwrap_or_default();
            let named = marks::named(&format!("group {id}"), unread, named, cx);
            let here = self.group == Group::Section(id.to_owned());
            named.or_else(|| {
                let new = marks::new_in_side(unread, here, cx);
                new.map(IntoElement::into_any_element)
            })
        };
        let red = |waiting: usize, cx: &App| count(waiting, cx).map(IntoElement::into_any_element);
        let mut lines = vec![];
        if !absent {
            lines.push(
                self.group(Group::Home, "home", red(asked, cx), cx)
                    .named("go home"),
            );
            let line = self.group(Group::Mentions, "alternate_email", red(mentions, cx), cx);
            lines.push(line.named("go alternate_email"));
            lines.push(
                self.group(Group::Starred, "star", None, cx)
                    .named("go star"),
            );
        }
        for id in sections {
            let name = self.group_name(&Group::Section(id.clone()), cx);
            let icon = match id.as_str() {
                "direct" => "person",
                "spaces" => "group",
                _ => "label",
            };
            let held = DraggedSection(Dragged {
                id: id.clone(),
                name: name.clone(),
            });
            let (view, onto) = (cx.entity().downgrade(), id.clone());
            let line = self.section(&id, icon, new(&id, cx), cx);
            let line = line
                .on_drag(held, move |held, _, _, cx| {
                    let _ = view.update(cx, |this, _| this.holds_room = false);
                    let held = held.0.clone();
                    cx.new(|_| held)
                })
                .drag_over::<DraggedSection>(|line, _, _, cx| {
                    line.border_t_2().border_color(cx.paint().on_chrome)
                })
                .on_drop(cx.listener(move |this, held: &DraggedSection, window, cx| {
                    let section = held.0.id.clone();
                    this.book.update(cx, |book, cx| {
                        book.move_section(&section, &onto, window, cx);
                    });
                }));
            lines.push(line.named(match icon {
                "label" => format!("section {name}"),
                _ => format!("go {id}"),
            }));
        }
        let here = self.group == Group::Apps;
        let told = marks::new_in_side(told, here, cx).map(IntoElement::into_any_element);
        lines.push(
            self.group(Group::Apps, "grid_view", told, cx)
                .named("go apps"),
        );
        let create = (!absent).then(|| {
            side_row("new section", cx.text("chat.sections.create"), false, cx)
                .min_h(px(LINE))
                .opacity(0.8)
                .child(symbol("add").size(px(20.)).flex_none())
                .child(self.words(cx.text("chat.sections.create")))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.name_section(None, None, window, cx);
                }))
                .named("create-section")
        });
        // While a conversation is dragged there is a place to make a section of it.
        let onto = (cx.has_active_drag() && self.holds_room).then(|| {
            row()
                .id("new-section")
                .relative()
                .gap(px(8.))
                .m(px(8.))
                .p(px(10.))
                .rounded(px(8.))
                .border_1()
                .border_dashed()
                .text_size(px(12.))
                .drag_over::<Dragged>(|place, _, _, cx| place.bg(cx.paint().side_selected))
                .on_drop(cx.listener(|this, dragged: &Dragged, window, cx| {
                    this.name_section(None, Some(dragged.id.clone()), window, cx);
                }))
                .child(symbol("drive_file_move").size(px(20.)).flex_none())
                .child(div().flex_1().says(cx.text("chat.sections.drop")))
                .named("new-section")
        });
        let label = cx.text("chat.settings.title");
        let settings = side_button("chat-settings", "settings", label, cx)
            .on_click(cx.listener(|this, _, window, cx| this.settings(window, cx)))
            .named("chat-settings");
        side(cx)
            .relative()
            .child(side_head(cx.text("chat.name"), settings))
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .size_full()
                        .pb(px(12.))
                        .children(lines)
                        .child(div().h(px(12.)))
                        .children(create)
                        .children(onto)
                        .overflow_y_scrollbar(),
                ),
            )
            .named("side")
    }

    /// How much is new in each section, and how often the person is named in it.
    fn new_in(&self, cx: &App) -> HashMap<String, (i64, i64)> {
        let book = self.book.read(cx);
        let mut new: HashMap<String, (i64, i64)> = HashMap::new();
        for room in book.all() {
            let unread = if room.muted() { 0 } else { room.unread };
            if unread > 0 || room.mentions > 0 {
                let of = new.entry(book.place_of(&room.id)).or_default();
                *of = (of.0 + unread, of.1 + room.mentions);
            }
        }
        new
    }

    fn words(&self, words: SharedString) -> Div {
        let words = div().child(ows_ui::cut::cut(words));
        words.flex_1().min_w_0().truncate()
    }

    /// One group. The page fills some of these signs while their list is open.
    fn group(
        &self,
        group: Group,
        icon: &'static str,
        new: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let here = self.group == group;
        let sign = match icon {
            "home" if here => "home-fill",
            "star" if here => "star-fill",
            _ => icon,
        };
        let name = self.group_name(&group, cx);
        let id = match &group {
            Group::Section(id) => id.clone(),
            _ => icon.to_owned(),
        };
        side_row(
            SharedString::from(format!("group {id}")),
            name.clone(),
            here,
            cx,
        )
        .min_h(px(LINE))
        .child(symbol(sign).size(px(20.)).flex_none())
        .child(self.words(name))
        .children(new)
        .on_click(cx.listener(move |this, _, window, cx| {
            this.turn_to(group.clone(), window, cx);
        }))
    }

    /// A group that takes conversations that are dropped on it, and has a menu.
    fn section(
        &self,
        id: &str,
        icon: &'static str,
        new: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let group = Group::Section(id.to_owned());
        let (here, name) = (self.group == group, self.group_name(&group, cx));
        let (dropped, menu, pressed) = (id.to_owned(), id.to_owned(), id.to_owned());
        let label = cx.text_with("chat.sections.options", &[("name", (&*name).into())]);
        let button = SharedString::from(format!("section-menu {id}"));
        let (measure, at) = trigger();
        let button = side_row_button(button, "more_vert", label, here, cx)
            .child(measure)
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.section_menu(&menu, at(), window, cx);
            }))
            .named(format!("section-menu {name}"));
        // The menu takes the place of what is new while the mouse is on the line.
        let more = div()
            .absolute()
            .ends_at(px(2.))
            .top(px((LINE - 28.) / 2.))
            .invisible()
            .group_hover("group", |more| more.visible())
            .child(button);
        let new = new.map(|new| {
            let new = div().flex_none().child(new);
            let new = new.group_hover("group", |new| new.invisible());
            new.into_any_element()
        });
        self.group(group, icon, new, cx)
            .group("group")
            .drag_over::<Dragged>(|line, _, _, cx| {
                let paint = cx.paint();
                line.bg(paint.side_selected)
                    .text_color(paint.on_side_selected)
            })
            .on_drop(cx.listener(move |this, dragged: &Dragged, window, cx| {
                let (room, section) = (dragged.id.clone(), dropped.clone());
                this.book
                    .update(cx, |book, cx| book.put(&room, &section, window, cx));
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.section_menu(&pressed, event.position.into(), window, cx);
                }),
            )
            .child(more)
    }
}
